use anyhow::Result;
use eframe::egui;
use image::RgbaImage;
use prism_audio::{
    AudioAnalyzer, AudioFrame, AudioPlayer, AudioTrack, extract_palette, generate_demo_track,
    load_audio_file, load_lyrics_file,
};
use prism_export::{
    AudioExportMode, ExportOutcome, ExportSettings, RateControlMode, VideoCodec,
    dsp_config_from_scene, export_video_cancellable, render_snapshot_png,
};
use prism_render::PrismRenderer;
use prism_scene::{
    BackgroundMode, BarStyle, InfoLayout, MirrorMode, PresetId, SceneBeatMode, SceneConfig,
    ShowcaseStyle, SpectrumLayout, preset_scene,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub fn run_gui(initial_preset: PresetId, initial_audio: Option<PathBuf>) -> Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PrismViz Studio — PC 音频可视化与 3D 玻璃立体专辑渲染器")
            .with_inner_size([1480.0, 880.0])
            .with_min_inner_size([1024.0, 640.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "PrismViz Studio",
        options,
        Box::new(move |cc| {
            setup_cjk_fonts(&cc.egui_ctx);
            setup_studio_theme(&cc.egui_ctx);
            Ok(Box::new(PrismStudioApp::new(cc, initial_preset, initial_audio)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("eframe error: {e}"))
}

fn setup_cjk_fonts(ctx: &egui::Context) {
    let font_candidates = [
        "/usr/share/fonts/sarasa-gothic/Noto Sans SC (TrueType).otf",
        "/usr/share/fonts/sarasa-gothic/Sarasa-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    ];
    for p in font_candidates {
        if let Ok(bytes) = std::fs::read(p) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "cjk".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "cjk".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("cjk".to_owned());
            ctx.set_fonts(fonts);
            break;
        }
    }
}

fn setup_studio_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgb(16, 18, 26);
    visuals.panel_fill = egui::Color32::from_rgb(18, 20, 30);
    visuals.extreme_bg_color = egui::Color32::from_rgb(10, 12, 18);
    ctx.set_visuals(visuals);
}

struct ExportJobState {
    running: Arc<AtomicBool>,
    cancel_flag: Arc<AtomicBool>,
    current: Arc<AtomicU32>,
    total: Arc<AtomicU32>,
    status_msg: Arc<Mutex<String>>,
}

struct PrismStudioApp {
    scene: SceneConfig,
    active_preset: PresetId,
    track: Arc<AudioTrack>,
    custom_bg: Option<RgbaImage>,
    player: AudioPlayer,
    analyzer: AudioAnalyzer,
    last_audio: AudioFrame,

    renderer: Option<PrismRenderer>,
    viewport_tex_id: Option<egui::TextureId>,
    preview_size: (u32, u32),
    last_instant: Instant,
    manual_time: f32,
    volume: f32,

    export_settings: ExportSettings,
    export_job: ExportJobState,
    status_toast: String,
}

impl PrismStudioApp {
    fn new(
        cc: &eframe::CreationContext<'_>,
        initial_preset: PresetId,
        initial_audio: Option<PathBuf>,
    ) -> Self {
        let track = Arc::new(
            initial_audio
                .as_deref()
                .and_then(|p| load_audio_file(p).ok())
                .unwrap_or_else(|| generate_demo_track(30.0)),
        );
        let mut scene = preset_scene(initial_preset);
        scene.apply_palette([
            track.palette.primary,
            track.palette.secondary,
            track.palette.accent,
            track.palette.deep,
        ]);

        let preview_size = (1280, 720);
        let mut renderer = None;
        let mut viewport_tex_id = None;

        if let Some(rs) = cc.wgpu_render_state.as_ref() {
            let mut r = PrismRenderer::new_with_device(
                Arc::new(rs.device.clone()),
                Arc::new(rs.queue.clone()),
                preview_size.0,
                preview_size.1,
            );
            r.set_cover_image(&track.cover_art);
            let tex_id = rs.renderer.write().register_native_texture(
                &rs.device,
                r.output_view(),
                wgpu::FilterMode::Linear,
            );
            renderer = Some(r);
            viewport_tex_id = Some(tex_id);
        }

        let player = AudioPlayer::new(Arc::clone(&track));
        player.set_playing(true);

        Self {
            scene,
            active_preset: initial_preset,
            track,
            custom_bg: None,
            player,
            analyzer: AudioAnalyzer::new(2048),
            last_audio: AudioFrame::default(),
            renderer,
            viewport_tex_id,
            preview_size,
            last_instant: Instant::now(),
            manual_time: 0.0,
            volume: 0.85,
            export_settings: ExportSettings::default(),
            export_job: ExportJobState {
                running: Arc::new(AtomicBool::new(false)),
                cancel_flag: Arc::new(AtomicBool::new(false)),
                current: Arc::new(AtomicU32::new(0)),
                total: Arc::new(AtomicU32::new(1)),
                status_msg: Arc::new(Mutex::new(String::new())),
            },
            status_toast: "就绪 · 已载入内置演示音轨，可直接拖动右侧参数实时预览 3D 玻璃板效果"
                .to_string(),
        }
    }

    fn apply_preset(&mut self, pid: PresetId) {
        self.active_preset = pid;
        self.scene = preset_scene(pid);
        if self.custom_bg.is_some() && pid != PresetId::FluidGlassLyrics {
            self.scene.background.mode = BackgroundMode::CustomImage;
        }
        self.sync_palette_from_cover();
        self.status_toast = format!("已切换预设：{}", pid.display_name());
    }

    fn sync_palette_from_cover(&mut self) {
        let p = self.track.palette;
        self.scene
            .apply_palette([p.primary, p.secondary, p.accent, p.deep]);
    }

    fn load_new_audio(&mut self, path: PathBuf) {
        match load_audio_file(&path) {
            Ok(t) => {
                self.track = Arc::new(t);
                if let Some(ref mut r) = self.renderer {
                    r.set_cover_image(&self.track.cover_art);
                }
                self.player = AudioPlayer::new(Arc::clone(&self.track));
                self.player.set_volume(self.volume);
                self.player.set_playing(true);
                self.analyzer.reset();
                self.manual_time = 0.0;
                self.sync_palette_from_cover();
                self.status_toast = format!("已载入音频：{}", self.track.metadata.title);
            }
            Err(e) => {
                self.status_toast = format!("音频解码失败：{e:#}");
            }
        }
    }

    fn trigger_video_export(&mut self, output_path: PathBuf) {
        if self.export_job.running.load(Ordering::Relaxed) {
            return;
        }
        let mut settings = self.export_settings.clone();
        settings.output_path = output_path.clone();
        let scene = self.scene.clone();
        let track = Arc::clone(&self.track);
        let bg = self.custom_bg.clone();

        let running = Arc::clone(&self.export_job.running);
        let cancel_flag = Arc::clone(&self.export_job.cancel_flag);
        let current = Arc::clone(&self.export_job.current);
        let total = Arc::clone(&self.export_job.total);
        let msg = Arc::clone(&self.export_job.status_msg);

        cancel_flag.store(false, Ordering::Release);
        running.store(true, Ordering::Release);
        current.store(0, Ordering::Relaxed);
        total.store(1, Ordering::Relaxed);
        if let Ok(mut m) = msg.lock() {
            *m = format!("正在 GPU 渲染导出 -> {}", output_path.display());
        }

        std::thread::spawn(move || {
            let res = export_video_cancellable(
                &scene,
                &track,
                bg.as_ref(),
                &settings,
                &cancel_flag,
                |c, t| {
                    current.store(c, Ordering::Relaxed);
                    total.store(t, Ordering::Relaxed);
                },
            );
            if let Ok(mut m) = msg.lock() {
                *m = match res {
                    Ok(ExportOutcome::Completed { .. }) => {
                        format!("视频导出完成：{}", output_path.display())
                    }
                    Ok(ExportOutcome::CancelledKept {
                        frames,
                        duration_sec,
                    }) => format!(
                        "已强制终止，已保留 MKV 片段（{frames} 帧 / {duration_sec:.1}s）：{}",
                        output_path.display()
                    ),
                    Ok(ExportOutcome::CancelledDeleted { frames }) => {
                        format!("已强制终止导出并删除未完成文件（中断于第 {frames} 帧）")
                    }
                    Err(e) => format!("导出失败：{e:#}"),
                };
            }
            running.store(false, Ordering::Release);
        });
    }
}

impl eframe::App for PrismStudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let dt = (now - self.last_instant).as_secs_f32().clamp(0.001, 0.05);
        self.last_instant = now;

        // Spacebar play/pause shortcut
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) && !ctx.egui_wants_keyboard_input() {
            self.player.toggle();
        }

        let time_sec = if self.player.is_playing() {
            let pos = self.player.position_sec();
            if pos >= self.track.duration_sec - 0.02 {
                self.player.seek_sec(0.0);
                0.0
            } else {
                self.manual_time = pos;
                pos
            }
        } else {
            self.manual_time
        };

        let dsp_cfg = dsp_config_from_scene(&self.scene);
        self.last_audio = self.analyzer.analyze(&self.track, time_sec, dt, &dsp_cfg);
        if let Some(ref mut r) = self.renderer {
            r.render_frame(&self.scene, &self.track, &self.last_audio, dt);
        }

        // --- TOP TOOLBAR ---
        egui::Panel::top("top_bar").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.strong("◆ PrismViz");
                ui.separator();

                for pid in PresetId::ALL {
                    let selected = self.active_preset == pid;
                    if ui.selectable_label(selected, pid.display_name()).clicked() {
                        self.apply_preset(pid);
                    }
                }
                ui.separator();

                if ui.button("📂 音频").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Audio", &["mp3", "flac", "wav", "ogg", "m4a", "aac", "opus"])
                        .pick_file()
                    {
                        self.load_new_audio(p);
                    }
                }
                if ui.button("🖼 背景图").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                    {
                        match image::open(&p) {
                            Ok(img) => {
                                let rgba = img.to_rgba8();
                                if let Some(ref mut r) = self.renderer {
                                    r.set_background_image(&rgba);
                                }
                                self.custom_bg = Some(rgba);
                                self.scene.background.mode = BackgroundMode::CustomImage;
                                self.status_toast = format!("已设置背景图：{}", p.display());
                            }
                            Err(e) => self.status_toast = format!("背景图加载失败：{e}"),
                        }
                    }
                }
                if ui.button("💿 换封面").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                        .pick_file()
                    {
                        match image::open(&p) {
                            Ok(img) => {
                                let rgba = img.to_rgba8();
                                let mut cloned = (*self.track).clone();
                                cloned.palette = extract_palette(&rgba);
                                cloned.cover_art = rgba;
                                if let Some(ref mut r) = self.renderer {
                                    r.set_cover_image(&cloned.cover_art);
                                }
                                self.track = Arc::new(cloned);
                                self.sync_palette_from_cover();
                                self.status_toast = format!("已替换封面并同步主色：{}", p.display());
                            }
                            Err(e) => self.status_toast = format!("封面加载失败：{e}"),
                        }
                    }
                }
                if ui.button("📝 歌词").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter(
                            "Lyrics",
                            &["lrc", "elrc", "ttml", "yrc", "qrc", "srt", "vtt", "ass", "txt"],
                        )
                        .pick_file()
                    {
                        match load_lyrics_file(&p) {
                            Ok(lrc) => {
                                let line_cnt = lrc.lines.len();
                                let word_cnt = lrc.lines.iter().filter(|l| l.has_word_timings()).count();
                                let mut cloned = (*self.track).clone();
                                cloned.lyrics = lrc;
                                self.track = Arc::new(cloned);
                                self.scene.info_panel.show_lyrics = true;
                                self.status_toast = format!(
                                    "已载入歌词（共 {line_cnt} 行，其中 {word_cnt} 行含逐字时间轴）：{}",
                                    p.display()
                                );
                            }
                            Err(e) => self.status_toast = format!("歌词解析失败：{e}"),
                        }
                    }
                }
                if ui.button("📸 存 PNG").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name("prismviz_snapshot.png")
                        .add_filter("PNG", &["png"])
                        .save_file()
                    {
                        match render_snapshot_png(
                            &self.scene,
                            &self.track,
                            self.custom_bg.as_ref(),
                            time_sec,
                            self.export_settings.width,
                            self.export_settings.height,
                            &p,
                        ) {
                            Ok(()) => self.status_toast = format!("已保存高分快照：{}", p.display()),
                            Err(e) => self.status_toast = format!("快照失败：{e:#}"),
                        }
                    }
                }
                if ui.button("🎬 导出视频").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .set_file_name("prismviz_render.mp4")
                        .add_filter("Video (MP4 / MKV / MOV)", &["mp4", "mkv", "mov"])
                        .save_file()
                    {
                        self.trigger_video_export(p);
                    }
                }
            });
            ui.add_space(4.0);
        });

        // --- RIGHT INSPECTOR PANEL ---
        egui::Panel::right("inspector")
            .default_size(360.0)
            .min_size(300.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("参数调节面板");
                    ui.separator();

                    // 1. 3D 立体专辑载体
                    egui::CollapsingHeader::new("🧊 3D 专辑载体（玻璃板 / CD / 黑胶 / 卡带）")
                        .default_open(true)
                        .show(ui, |ui| {
                            let st = &mut self.scene.stage3d;
                            ui.checkbox(&mut st.enabled, "启用 3D 立体载体");
                            ui.horizontal(|ui| {
                                ui.label("载体形态:");
                                egui::ComboBox::from_id_salt("showcase_style")
                                    .selected_text(match st.style {
                                        ShowcaseStyle::GlassSlab => "立体玻璃板 (Glass Slab)",
                                        ShowcaseStyle::CdJewel => "透明 CD 盒 + 旋转光盘",
                                        ShowcaseStyle::VinylSleeve => "黑胶唱片套 + 旋转黑胶",
                                        ShowcaseStyle::RetroCassette => "复古透明卡带机",
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut st.style, ShowcaseStyle::GlassSlab, "立体玻璃板 (Glass Slab)");
                                        if ui.selectable_value(&mut st.style, ShowcaseStyle::CdJewel, "透明 CD 盒 + 旋转光盘").clicked() {
                                            st.disc_extrude = st.disc_extrude.max(0.62);
                                        }
                                        if ui.selectable_value(&mut st.style, ShowcaseStyle::VinylSleeve, "黑胶唱片套 + 旋转黑胶").clicked() {
                                            st.disc_extrude = st.disc_extrude.max(0.68);
                                        }
                                        ui.selectable_value(&mut st.style, ShowcaseStyle::RetroCassette, "复古透明卡带机");
                                    });
                            });
                            ui.add(egui::Slider::new(&mut st.position[0], -1.4..=1.4).text("水平位置 X（负=左侧）"));
                            ui.add(egui::Slider::new(&mut st.position[1], -0.6..=0.6).text("垂直位置 Y"));
                            ui.add(egui::Slider::new(&mut st.scale, 0.35..=1.5).text("整体缩放"));
                            ui.add(egui::Slider::new(&mut st.yaw_deg, -55.0..=55.0).text("水平斜角 Yaw（正=朝右）"));
                            ui.add(egui::Slider::new(&mut st.pitch_deg, -35.0..=35.0).text("俯仰角 Pitch"));
                            ui.add(egui::Slider::new(&mut st.roll_deg, -25.0..=25.0).text("滚转角 Roll"));
                            ui.add(egui::Slider::new(&mut st.slab_thickness, 0.03..=0.34).text("玻璃板厚度"));
                            ui.add(egui::Slider::new(&mut st.corner_radius, 0.01..=0.64).text("边角圆度"));
                            ui.add(egui::Slider::new(&mut st.glass_ior, 1.15..=1.90).text("玻璃折射率 IOR"));
                            ui.add(egui::Slider::new(&mut st.glass_frosted, 0.0..=1.0).text("边缘磨砂度"));
                            ui.add(egui::Slider::new(&mut st.rim_glow, 0.0..=2.0).text("边缘菲涅尔发光"));
                            ui.add(egui::Slider::new(&mut st.specular_sweep, 0.0..=2.0).text("玻璃扫光强度"));
                            ui.add(egui::Slider::new(&mut st.float_amp, 0.0..=0.08).text("悬浮漂浮幅度"));
                            ui.add(egui::Slider::new(&mut st.beat_bounce, 0.0..=0.45).text("低音节拍弹跳"));
                            ui.add(egui::Slider::new(&mut st.floor_reflection, 0.0..=1.0).text("地板镜面倒影"));
                            if matches!(st.style, ShowcaseStyle::CdJewel | ShowcaseStyle::VinylSleeve) {
                                ui.add(egui::Slider::new(&mut st.disc_extrude, 0.0..=1.0).text("光盘/黑胶抽出量"));
                            }
                            if st.style != ShowcaseStyle::GlassSlab {
                                ui.add(egui::Slider::new(&mut st.disc_rpm, 0.0..=90.0).text("盘片/卷轴转速 RPM"));
                            }
                            ui.horizontal(|ui| {
                                ui.label("玻璃边缘色调:");
                                ui.color_edit_button_rgb(&mut st.glass_tint);
                            });
                        });

                    // 2. 背景与配色
                    egui::CollapsingHeader::new("🌌 背景与封面取色")
                        .default_open(false)
                        .show(ui, |ui| {
                            let bg = &mut self.scene.background;
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut bg.mode, BackgroundMode::CustomImage, "自定义背景图");
                                ui.selectable_value(&mut bg.mode, BackgroundMode::CoverBlur, "封面虚化");
                                ui.selectable_value(&mut bg.mode, BackgroundMode::FluidMesh, "流体渐变");
                            });
                            if bg.mode != BackgroundMode::FluidMesh {
                                ui.horizontal(|ui| {
                                    ui.label("比例适配:");
                                    egui::ComboBox::from_id_salt("bg_fit")
                                        .selected_text(match bg.fit_mode {
                                            prism_scene::BackgroundFit::FillCrop => "裁切铺满",
                                            prism_scene::BackgroundFit::AmbientGlow => "流光扩图",
                                            prism_scene::BackgroundFit::SoftMirror => "柔焦扩图",
                                        })
                                        .show_ui(ui, |ui| {
                                            ui.selectable_value(&mut bg.fit_mode, prism_scene::BackgroundFit::FillCrop, "裁切铺满 (FillCrop)");
                                            ui.selectable_value(&mut bg.fit_mode, prism_scene::BackgroundFit::AmbientGlow, "流光扩图 (AmbientGlow)");
                                            ui.selectable_value(&mut bg.fit_mode, prism_scene::BackgroundFit::SoftMirror, "柔焦扩图 (SoftMirror)");
                                        });
                                });
                                if bg.fit_mode != prism_scene::BackgroundFit::FillCrop {
                                    ui.add(egui::Slider::new(&mut bg.ambient_feather, 0.01..=0.35).text("扩图羽化过渡"));
                                }
                                if bg.fit_mode == prism_scene::BackgroundFit::AmbientGlow {
                                    ui.add(egui::Slider::new(&mut bg.ambient_glow, 0.0..=1.5).text("流光流动强度"));
                                }
                            }
                            ui.add(egui::Slider::new(&mut bg.blur, 0.0..=1.0).text("背景模糊度"));
                            ui.add(egui::Slider::new(&mut bg.brightness, 0.1..=1.4).text("亮度"));
                            ui.add(egui::Slider::new(&mut bg.saturation, 0.0..=2.0).text("饱和度"));
                            ui.add(egui::Slider::new(&mut bg.beat_zoom, 0.0..=0.15).text("节拍推拉缩放"));
                            ui.add(egui::Slider::new(&mut bg.drift_speed, 0.0..=0.8).text("背景流动速度"));
                            if ui.button("🎨 从当前封面自动同步全局配色").clicked() {
                                self.sync_palette_from_cover();
                            }
                        });

                    // 3. 曲目信息与歌词
                    egui::CollapsingHeader::new("🎵 曲目信息与同步歌词")
                        .default_open(false)
                        .show(ui, |ui| {
                            let info = &mut self.scene.info_panel;
                            ui.checkbox(&mut info.enabled, "显示曲目信息层");
                            ui.horizontal(|ui| {
                                ui.label("布局:");
                                egui::ComboBox::from_id_salt("info_layout")
                                    .selected_text(format!("{:?}", info.layout))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut info.layout, InfoLayout::RightOfCover, "右侧信息面板");
                                        ui.selectable_value(&mut info.layout, InfoLayout::GlassCardRight, "右侧毛玻璃歌词卡");
                                        ui.selectable_value(&mut info.layout, InfoLayout::BottomBar, "底部居中条");
                                        ui.selectable_value(&mut info.layout, InfoLayout::MinorityLowerThird, "Minority 左下标签卡");
                                        ui.selectable_value(&mut info.layout, InfoLayout::CenterRingPlayer, "8D 圆环居中播放条");
                                        ui.selectable_value(&mut info.layout, InfoLayout::EditorialHeader, "典雅衬线 OST 横幅");
                                        ui.selectable_value(&mut info.layout, InfoLayout::Hidden, "隐藏");
                                    });
                            });
                            ui.checkbox(&mut info.glass_card_bg, "毛玻璃卡片底板");
                            ui.add(egui::Slider::new(&mut info.glass_opacity, 0.05..=0.65).text("卡片透明度"));
                            ui.horizontal_wrapped(|ui| {
                                ui.checkbox(&mut info.show_title, "歌名");
                                ui.checkbox(&mut info.show_artist, "歌手");
                                ui.checkbox(&mut info.show_album, "专辑");
                                ui.checkbox(&mut info.show_badge, "规格徽章");
                                ui.checkbox(&mut info.show_progress, "进度条");
                                ui.checkbox(&mut info.show_lyrics, "同步歌词");
                                ui.checkbox(&mut info.karaoke_wipe, "逐字卡拉 OK 扫光");
                                ui.checkbox(&mut info.show_translation, "双语翻译");
                            });
                            ui.add(
                                egui::Slider::new(&mut info.lyric_offset_sec, -5.0..=5.0)
                                    .suffix(" s")
                                    .text("歌词时间偏移"),
                            );
                            ui.horizontal(|ui| {
                                ui.label("标题覆盖:");
                                ui.text_edit_singleline(&mut info.title_override);
                            });
                            ui.horizontal(|ui| {
                                ui.label("歌手覆盖:");
                                ui.text_edit_singleline(&mut info.artist_override);
                            });
                            ui.horizontal(|ui| {
                                ui.label("强调色:");
                                ui.color_edit_button_rgb(&mut info.accent_color);
                            });
                        });

                    // 4. 频谱、动态均衡与复古仪表
                    egui::CollapsingHeader::new("📊 频谱、动态均衡(AGC/EQ)与仪表")
                        .default_open(false)
                        .show(ui, |ui| {
                            let sp = &mut self.scene.spectrum;
                            ui.checkbox(&mut sp.enabled, "启用频谱层");
                            ui.horizontal(|ui| {
                                ui.label("布局:");
                                egui::ComboBox::from_id_salt("spec_layout")
                                    .selected_text(format!("{:?}", sp.layout))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut sp.layout, SpectrumLayout::RightDocked, "右侧停靠");
                                        ui.selectable_value(&mut sp.layout, SpectrumLayout::BottomFull, "底部通栏");
                                        ui.selectable_value(&mut sp.layout, SpectrumLayout::CircleCenter, "中心圆环");
                                        ui.selectable_value(&mut sp.layout, SpectrumLayout::CircleHalo, "8D 双环青蓝光环");
                                        ui.selectable_value(&mut sp.layout, SpectrumLayout::PolygonCenter, "中心多边形");
                                        ui.selectable_value(&mut sp.layout, SpectrumLayout::WaveformLine, "波形曲线");
                                    });
                            });
                            ui.horizontal(|ui| {
                                ui.label("样式:");
                                egui::ComboBox::from_id_salt("spec_style")
                                    .selected_text(format!("{:?}", sp.style))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut sp.style, BarStyle::RoundBars, "圆角柱");
                                        ui.selectable_value(&mut sp.style, BarStyle::Bars, "矩形柱");
                                        ui.selectable_value(&mut sp.style, BarStyle::SharpBars, "斜切柱");
                                        ui.selectable_value(&mut sp.style, BarStyle::MirrorBars, "双向镜像柱");
                                        ui.selectable_value(&mut sp.style, BarStyle::Line, "连续折线");
                                    });
                            });
                            ui.add(egui::Slider::new(&mut sp.bar_count, 16..=160).text("频段柱数"));
                            ui.add(egui::Slider::new(&mut sp.height_scale, 0.3..=2.2).text("高度倍率"));
                            ui.add(egui::Slider::new(&mut self.scene.dsp.gain, 0.4..=3.2).text("总增益"));
                            ui.add(egui::Slider::new(&mut self.scene.dsp.smooth, 0.1..=0.94).text("频谱阻尼平滑"));
                            ui.checkbox(&mut self.scene.dsp.mirror, "频谱对称镜像");
                            ui.checkbox(&mut sp.mini_waveform_under_cover, "封面下方迷你波形");
                            ui.horizontal(|ui| {
                                ui.label("渐变色:");
                                ui.color_edit_button_rgb(&mut sp.color_from);
                                ui.color_edit_button_rgb(&mut sp.color_to);
                            });

                            ui.separator();
                            ui.strong("动态响度均衡 & 低频 / Kick 跳动驱动");
                            ui.horizontal(|ui| {
                                ui.label("跳动触发源:");
                                egui::ComboBox::from_id_salt("beat_mode")
                                    .selected_text(match self.scene.dsp.beat_mode {
                                        SceneBeatMode::KickTransient => "底鼓 Kick 瞬态 (42~120Hz · 推荐)",
                                        SceneBeatMode::LowFreqEnvelope => "纯低频包络 (<140Hz)",
                                        SceneBeatMode::SpectrumRange => "自定义频段框选",
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(
                                            &mut self.scene.dsp.beat_mode,
                                            SceneBeatMode::KickTransient,
                                            "底鼓 Kick 瞬态 (42~120Hz · 推荐)",
                                        );
                                        ui.selectable_value(
                                            &mut self.scene.dsp.beat_mode,
                                            SceneBeatMode::LowFreqEnvelope,
                                            "纯低频包络 (<140Hz)",
                                        );
                                        ui.selectable_value(
                                            &mut self.scene.dsp.beat_mode,
                                            SceneBeatMode::SpectrumRange,
                                            "自定义频段框选",
                                        );
                                    });
                            });
                            ui.add(
                                egui::Slider::new(&mut self.scene.dsp.kick_sensitivity, 0.3..=2.5)
                                    .text("低频 / Kick 灵敏度"),
                            );
                            ui.add(
                                egui::Slider::new(&mut self.scene.dsp.auto_level, 0.0..=1.0)
                                    .text("自适应响度均衡 AGC"),
                            );
                            ui.add(
                                egui::Slider::new(&mut self.scene.dsp.transient_beat, 0.0..=1.0)
                                    .text("瞬态重拍剥离（防音墙常驻）"),
                            );
                            ui.add(
                                egui::Slider::new(&mut self.scene.dsp.beat_smooth, 0.25..=0.95)
                                    .text("回落弹性阻尼"),
                            );
                            ui.small(format!(
                                "音轨基准 RMS: {:.3} · 实时 AGC: {:.2}x",
                                self.track.reference_rms, self.last_audio.agc_gain
                            ));

                            ui.separator();
                            ui.strong("视觉三段均衡 (Visual EQ)");
                            ui.add(egui::Slider::new(&mut self.scene.dsp.eq_low, 0.2..=2.0).text("低频 Bass EQ"));
                            ui.add(egui::Slider::new(&mut self.scene.dsp.eq_mid, 0.2..=2.0).text("中频 Mid EQ"));
                            ui.add(egui::Slider::new(&mut self.scene.dsp.eq_high, 0.2..=2.0).text("高频 Treble EQ"));

                            ui.separator();
                            ui.checkbox(&mut self.scene.meters.show_vu, "显示双声道模拟 VU 指针表");
                            ui.checkbox(&mut self.scene.meters.show_lissajous, "显示立体声李萨如示波器");
                        });

                    // 5. 粒子系统
                    egui::CollapsingHeader::new("✨ 2D/3D 粒子系统")
                        .default_open(false)
                        .show(ui, |ui| {
                            let pt = &mut self.scene.particles;
                            ui.checkbox(&mut pt.enabled, "启用粒子");
                            ui.add(egui::Slider::new(&mut pt.count, 10..=420).text("粒子数量"));
                            ui.add(egui::Slider::new(&mut pt.depth_3d, 0.0..=5.0).text("3D 透视景深（0=2D）"));
                            ui.add(egui::Slider::new(&mut pt.speed, 0.05..=1.2).text("基础速度"));
                            ui.add(egui::Slider::new(&mut pt.beat_boost, 0.0..=3.0).text("节拍冲刺"));
                            ui.add(egui::Slider::new(&mut pt.vortex, -1.0..=1.0).text("旋涡力场"));
                            ui.add(egui::Slider::new(&mut pt.trail, 0.0..=1.0).text("速度拖尾"));
                            ui.add(egui::Slider::new(&mut pt.opacity, 0.05..=1.0).text("不透明度"));
                        });

                    // 6. 后处理特效
                    egui::CollapsingHeader::new("🎛 GPU 后处理特效（Bloom / 色散 / 镜像）")
                        .default_open(false)
                        .show(ui, |ui| {
                            let fx = &mut self.scene.postfx;
                            ui.add(egui::Slider::new(&mut fx.bloom_strength, 0.0..=1.2).text("HDR Bloom 辉光"));
                            ui.add(egui::Slider::new(&mut fx.rgb_split_amount, 0.0..=0.6).text("RGB 色散基础量"));
                            ui.add(egui::Slider::new(&mut fx.rgb_split_beat_react, 0.0..=1.5).text("RGB 色散节拍联动"));
                            ui.add(egui::Slider::new(&mut fx.motion_blur_amount, 0.0..=0.8).text("径向运动模糊"));
                            ui.horizontal(|ui| {
                                ui.label("镜像特效:");
                                egui::ComboBox::from_id_salt("mirror_mode")
                                    .selected_text(format!("{:?}", fx.mirror_mode))
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut fx.mirror_mode, MirrorMode::None, "无");
                                        ui.selectable_value(&mut fx.mirror_mode, MirrorMode::Horizontal, "水平镜像");
                                        ui.selectable_value(&mut fx.mirror_mode, MirrorMode::Vertical, "垂直镜像");
                                        ui.selectable_value(&mut fx.mirror_mode, MirrorMode::Quad, "四象限万花筒");
                                    });
                            });
                            ui.add(egui::Slider::new(&mut fx.vignette, 0.0..=0.85).text("电影暗角"));
                            ui.add(egui::Slider::new(&mut fx.film_grain, 0.0..=0.08).text("胶片颗粒"));
                            ui.add(egui::Slider::new(&mut fx.exposure, 0.6..=1.5).text("曝光"));
                        });

                    // 7. 视频导出配置
                    egui::CollapsingHeader::new("🎬 离线视频导出设置 (硬编 / AV1 软编 / 音频直拷)")
                        .default_open(false)
                        .show(ui, |ui| {
                            let es = &mut self.export_settings;
                            ui.horizontal(|ui| {
                                if ui.button("1080p 16:9").clicked() {
                                    es.width = 1920;
                                    es.height = 1080;
                                }
                                if ui.button("4K 16:9").clicked() {
                                    es.width = 3840;
                                    es.height = 2160;
                                }
                                if ui.button("竖屏 9:16").clicked() {
                                    es.width = 1080;
                                    es.height = 1920;
                                }
                            });
                            ui.add(egui::Slider::new(&mut es.fps, 24..=120).text("帧率 FPS"));

                            ui.horizontal(|ui| {
                                ui.label("视频编码器:");
                                egui::ComboBox::from_id_salt("video_codec")
                                    .selected_text(es.codec.label())
                                    .show_ui(ui, |ui| {
                                        for c in VideoCodec::ALL {
                                            if ui.selectable_value(&mut es.codec, c, c.label()).clicked() {
                                                es.quality = c.default_quality();
                                            }
                                        }
                                    });
                            });

                            if es.codec.supports_rate_control() {
                                ui.horizontal(|ui| {
                                    ui.label("码控方式:");
                                    ui.selectable_value(
                                        &mut es.rate_control,
                                        RateControlMode::Quality,
                                        format!("质量优先 ({})", es.codec.quality_param_name()),
                                    );
                                    ui.selectable_value(
                                        &mut es.rate_control,
                                        RateControlMode::Bitrate,
                                        "目标码率 (Mbps)",
                                    );
                                });

                                match es.rate_control {
                                    RateControlMode::Quality => {
                                        let (qmin, qmax) = es.codec.quality_range();
                                        let qlabel = format!(
                                            "{} 质量（越小画质越高，推荐 {}）",
                                            es.codec.quality_param_name(),
                                            es.codec.default_quality()
                                        );
                                        ui.add(egui::Slider::new(&mut es.quality, qmin..=qmax).text(qlabel));
                                    }
                                    RateControlMode::Bitrate => {
                                        ui.add(
                                            egui::Slider::new(&mut es.bitrate_mbps, 2..=100)
                                                .suffix(" Mbps")
                                                .text("目标视频码率"),
                                        );
                                    }
                                }

                                if es.codec.is_av1_soft() {
                                    let max_p = if es.codec == VideoCodec::LibSvtAv1 { 13 } else { 8 };
                                    es.av1_speed_preset = es.av1_speed_preset.min(max_p);
                                    let plabel = if es.codec == VideoCodec::LibSvtAv1 {
                                        "SVT-AV1 速度 Preset（越小压缩率越高，推荐 5~8）"
                                    } else {
                                        "libaom cpu-used（越大越快，推荐 4~6）"
                                    };
                                    ui.add(egui::Slider::new(&mut es.av1_speed_preset, 0..=max_p).text(plabel));
                                }
                            }

                            ui.separator();
                            ui.horizontal(|ui| {
                                ui.label("音频流:");
                                egui::ComboBox::from_id_salt("audio_export_mode")
                                    .selected_text(es.audio_mode.label())
                                    .show_ui(ui, |ui| {
                                        for m in AudioExportMode::ALL {
                                            ui.selectable_value(&mut es.audio_mode, m, m.label());
                                        }
                                    });
                            });
                            if es.audio_mode == AudioExportMode::StreamCopy {
                                ui.small("提示：MP4 原生支持 FLAC/AAC/MP3/Opus 音频流无损直拷；如需封装极冷门格式建议保存为 .mkv");
                            }
                            ui.small("强制终止策略：MP4 自动删除未完成文件；MKV 封装并保留已导出片段");
                            if self.export_job.running.load(Ordering::Acquire) {
                                let cancel_btn = egui::Button::new("⏹ 强制终止导出")
                                    .fill(egui::Color32::from_rgb(175, 42, 42));
                                if ui.add(cancel_btn).clicked() {
                                    self.export_job.cancel_flag.store(true, Ordering::Release);
                                }
                            }
                        });
                });
            });

        // --- BOTTOM PLAYBACK TRANSPORT & EXPORT STATUS ---
        egui::Panel::bottom("transport").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let play_txt = if self.player.is_playing() { "⏸ 暂停" } else { "▶ 播放" };
                if ui.button(play_txt).clicked() {
                    self.player.toggle();
                }

                let mut t = time_sec;
                let dur = self.track.duration_sec.max(0.1);
                let slider = ui.add(
                    egui::Slider::new(&mut t, 0.0..=dur)
                        .show_value(false)
                        .trailing_fill(true),
                );
                if slider.changed() {
                    self.manual_time = t;
                    self.player.seek_sec(t);
                }

                ui.label(format!(
                    "{:02}:{:02} / {:02}:{:02}",
                    time_sec as u32 / 60,
                    time_sec as u32 % 60,
                    dur as u32 / 60,
                    dur as u32 % 60
                ));
                ui.separator();
                ui.label("🔊");
                if ui
                    .add(egui::Slider::new(&mut self.volume, 0.0..=1.2).show_value(false))
                    .changed()
                {
                    self.player.set_volume(self.volume);
                }
                ui.separator();
                ui.label(format!(
                    "Beat: {:>3}% · AGC: {:.2}x",
                    (self.last_audio.beat * 100.0) as u32,
                    self.last_audio.agc_gain
                ));
            });

            if self.export_job.running.load(Ordering::Acquire) {
                let c = self.export_job.current.load(Ordering::Relaxed);
                let t = self.export_job.total.load(Ordering::Relaxed).max(1);
                let frac = c as f32 / t as f32;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_width((ui.available_width() - 125.0).max(120.0))
                            .text(format!("GPU 离线渲染中：{c}/{t} ({:.1}%)", frac * 100.0)),
                    );
                    let cancel_btn = egui::Button::new("⏹ 强制终止")
                        .fill(egui::Color32::from_rgb(175, 42, 42));
                    if ui.add(cancel_btn).clicked() {
                        self.export_job.cancel_flag.store(true, Ordering::Release);
                    }
                });
            } else {
                let export_msg = self
                    .export_job
                    .status_msg
                    .lock()
                    .map(|s| s.clone())
                    .unwrap_or_default();
                let line = if !export_msg.is_empty() {
                    export_msg
                } else {
                    self.status_toast.clone()
                };
                ui.small(line);
            }
            ui.add_space(4.0);
        });

        // --- CENTRAL ZERO-COPY GPU PREVIEW VIEWPORT ---
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(8, 10, 15)))
            .show(ui, |ui| {
                if let Some(tex_id) = self.viewport_tex_id {
                    let avail = ui.available_size();
                    let aspect = self.preview_size.0 as f32 / self.preview_size.1 as f32;
                    let draw_size = if avail.x / avail.y.max(1.0) > aspect {
                        egui::vec2(avail.y * aspect, avail.y)
                    } else {
                        egui::vec2(avail.x, avail.x / aspect)
                    };
                    ui.centered_and_justified(|ui| {
                        ui.image(egui::load::SizedTexture::new(tex_id, draw_size));
                    });
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label("GPU 预览初始化中...");
                    });
                }
            });

        ctx.request_repaint();
    }
}
