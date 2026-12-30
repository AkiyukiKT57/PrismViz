import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

QQC2.ScrollView {
    id: root
    clip: true
    QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff

    property bool _syncing: false

    readonly property var layoutModel: [
        { text: "右侧停靠 (RightDocked)", value: "RightDocked" },
        { text: "底部通栏 (BottomFull)", value: "BottomFull" },
        { text: "中心圆环 (CircleCenter)", value: "CircleCenter" },
        { text: "8D 双环青蓝光环 (CircleHalo)", value: "CircleHalo" },
        { text: "中心多边形 (PolygonCenter)", value: "PolygonCenter" },
        { text: "示波折线 (WaveformLine)", value: "WaveformLine" }
    ]

    readonly property var barStyleModel: [
        { text: "圆角柱 (RoundBars)", value: "RoundBars" },
        { text: "矩形方柱 (Bars)", value: "Bars" },
        { text: "锐利尖柱 (SharpBars)", value: "SharpBars" },
        { text: "连续线条 (Line)", value: "Line" },
        { text: "镜像对称柱 (MirrorBars)", value: "MirrorBars" }
    ]

    readonly property var beatModeModel: [
        { text: "底鼓瞬态检测 (KickTransient · 42–120Hz)", value: "KickTransient" },
        { text: "纯低频包络 (LowFreqEnvelope · <140Hz)", value: "LowFreqEnvelope" },
        { text: "自定义频段框选 (SpectrumRange)", value: "SpectrumRange" }
    ]

    function syncAll() {
        _syncing = true
        specEnabledSw.checked = Boolean(prism.getParam("spectrum", "enabled", true))
        miniWaveSw.checked = Boolean(prism.getParam("spectrum", "mini_waveform_under_cover", false))

        const lay = String(prism.getParam("spectrum", "layout", "RightDocked"))
        const li = layoutModel.findIndex(x => x.value === lay)
        specLayoutCombo.currentIndex = li >= 0 ? li : 0

        const sty = String(prism.getParam("spectrum", "style", "RoundBars"))
        const si = barStyleModel.findIndex(x => x.value === sty)
        specStyleCombo.currentIndex = si >= 0 ? si : 0

        specFromColor.color = prism.getColorParam("spectrum", "color_from", "#38d9ff")
        specToColor.color = prism.getColorParam("spectrum", "color_to", "#c06eff")

        mirrorSw.checked = Boolean(prism.getParam("dsp", "mirror", false))
        const bm = String(prism.getParam("dsp", "beat_mode", "KickTransient"))
        const bi = beatModeModel.findIndex(x => x.value === bm)
        beatModeCombo.currentIndex = bi >= 0 ? bi : 0

        vuSw.checked = Boolean(prism.getParam("meters", "show_vu", false))
        lissajousSw.checked = Boolean(prism.getParam("meters", "show_lissajous", false))
        _syncing = false
    }

    Component.onCompleted: syncAll()
    Connections {
        target: prism
        function onSceneRevisionChanged() { root.syncAll() }
    }

    ColumnLayout {
        width: root.availableWidth
        spacing: 0

        FormCard.FormHeader { title: "频谱形态与几何布局" }
        KdeFormCard {
            FormCard.FormSwitchDelegate {
                id: specEnabledSw
                text: "启用音频频谱"
                onToggled: if (!root._syncing) prism.setParam("spectrum", "enabled", checked)
            }

            FormCard.FormSwitchDelegate {
                id: miniWaveSw
                text: "封面下方迷你实时波形"
                description: "在左侧平面专辑封面正下方绘制紧凑白线示波器"
                onToggled: if (!root._syncing) prism.setParam("spectrum", "mini_waveform_under_cover", checked)
            }

            FormCard.FormComboBoxDelegate {
                id: specLayoutCombo
                text: "频谱布局"
                textRole: "text"
                valueRole: "value"
                model: root.layoutModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("spectrum", "layout", root.layoutModel[i].value)
                }
            }

            FormCard.FormComboBoxDelegate {
                id: specStyleCombo
                text: "频谱柱样式"
                textRole: "text"
                valueRole: "value"
                model: root.barStyleModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("spectrum", "style", root.barStyleModel[i].value)
                }
            }

            PrismSliderRow { label: "频谱柱数量"; section: "spectrum"; paramKey: "bar_count"; from: 16; to: 160; quantStep: 1; defaultValue: 64; integerMode: true }
            PrismSliderRow { label: "柱宽占比"; section: "spectrum"; paramKey: "bar_width_ratio"; from: 0.15; to: 0.95; quantStep: 0.01; defaultValue: 0.65; decimals: 2 }
            PrismSliderRow { label: "高度倍率"; section: "spectrum"; paramKey: "height_scale"; from: 0.2; to: 2.5; quantStep: 0.02; defaultValue: 1.0; decimals: 2; suffix: "x" }
            PrismSliderRow { label: "辉光强度"; section: "spectrum"; paramKey: "glow"; from: 0.0; to: 2.0; quantStep: 0.02; defaultValue: 0.65; decimals: 2 }
            PrismSliderRow { label: "不透明度"; section: "spectrum"; paramKey: "opacity"; from: 0.05; to: 1.0; quantStep: 0.01; defaultValue: 0.92; decimals: 2 }
            PrismSliderRow { label: "多边形边数"; section: "spectrum"; paramKey: "polygon_sides"; from: 3; to: 12; quantStep: 1; defaultValue: 6; integerMode: true }
            PrismSliderRow { label: "圆环旋转速度"; section: "spectrum"; paramKey: "rotation_speed"; from: -2.0; to: 2.0; quantStep: 0.02; defaultValue: 0.0; decimals: 2 }

            FormCard.FormColorDelegate {
                id: specFromColor
                text: "频谱渐变起始色"
                onColorChanged: if (!root._syncing) prism.setColorParam("spectrum", "color_from", color)
            }
            FormCard.FormColorDelegate {
                id: specToColor
                text: "频谱渐变结束色"
                onColorChanged: if (!root._syncing) prism.setColorParam("spectrum", "color_to", color)
            }
        }

        FormCard.FormHeader { title: "DSP 底鼓节拍引擎与响度均衡 (AGC)" }
        KdeFormCard {
            FormCard.FormComboBoxDelegate {
                id: beatModeCombo
                text: "背景/画面跳动触发源"
                textRole: "text"
                valueRole: "value"
                model: root.beatModeModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("dsp", "beat_mode", root.beatModeModel[i].value)
                }
            }

            FormCard.FormSwitchDelegate {
                id: mirrorSw
                text: "左右对称镜像频谱"
                onToggled: if (!root._syncing) prism.setParam("dsp", "mirror", checked)
            }

            PrismSliderRow { label: "输入增益 Gain"; section: "dsp"; paramKey: "gain"; from: 0.2; to: 4.0; quantStep: 0.02; defaultValue: 1.45; decimals: 2; suffix: "x" }
            PrismSliderRow { label: "频谱平滑阻尼"; section: "dsp"; paramKey: "smooth"; from: 0.1; to: 0.96; quantStep: 0.01; defaultValue: 0.74; decimals: 2 }
            PrismSliderRow { label: "Kick 灵敏度"; section: "dsp"; paramKey: "kick_sensitivity"; from: 0.3; to: 2.5; quantStep: 0.02; defaultValue: 1.15; decimals: 2 }
            PrismSliderRow { label: "自适应响度 AGC"; description: "高能量音墙曲目下保持清晰层次不削顶"; section: "dsp"; paramKey: "auto_level"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.75; decimals: 2 }
            PrismSliderRow { label: "瞬态冲击权重"; section: "dsp"; paramKey: "transient_beat"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.78; decimals: 2 }
            PrismSliderRow { label: "节拍弹性回落"; section: "dsp"; paramKey: "beat_smooth"; from: 0.1; to: 0.96; quantStep: 0.01; defaultValue: 0.78; decimals: 2 }
        }

        FormCard.FormHeader { title: "三段视觉均衡器 (Visual EQ)" }
        KdeFormCard {
            PrismSliderRow { label: "低频权重 Low"; section: "dsp"; paramKey: "eq_low"; from: 0.0; to: 2.5; quantStep: 0.02; defaultValue: 1.0; decimals: 2; suffix: "x" }
            PrismSliderRow { label: "中频权重 Mid"; section: "dsp"; paramKey: "eq_mid"; from: 0.0; to: 2.5; quantStep: 0.02; defaultValue: 1.0; decimals: 2; suffix: "x" }
            PrismSliderRow { label: "高频权重 High"; section: "dsp"; paramKey: "eq_high"; from: 0.0; to: 2.5; quantStep: 0.02; defaultValue: 1.0; decimals: 2; suffix: "x" }
        }

        FormCard.FormHeader { title: "复古模拟仪表" }
        KdeFormCard {
            FormCard.FormSwitchDelegate {
                id: vuSw
                text: "双声道物理阻尼 VU 指针表"
                onToggled: if (!root._syncing) prism.setParam("meters", "show_vu", checked)
            }
            FormCard.FormSwitchDelegate {
                id: lissajousSw
                text: "立体声李萨如荧光示波器"
                onToggled: if (!root._syncing) prism.setParam("meters", "show_lissajous", checked)
            }
        }

        Item { Layout.preferredHeight: Kirigami.Units.largeSpacing * 2 }
    }
}
