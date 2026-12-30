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
        { text: "右侧毛玻璃卡片 (GlassCardRight)", value: "GlassCardRight" },
        { text: "极简右侧文字 (MinimalRight)", value: "MinimalRight" },
        { text: "底部横条 (BottomBar)", value: "BottomBar" },
        { text: "极简雪景底栏 (MinorityLowerThird)", value: "MinorityLowerThird" },
        { text: "8D 环心播放器 (CenterRingPlayer)", value: "CenterRingPlayer" },
        { text: "编辑部衬线顶栏 (EditorialHeader)", value: "EditorialHeader" }
    ]

    function syncAll() {
        _syncing = true
        enabledSw.checked = Boolean(prism.getParam("info_panel", "enabled", true))
        const lay = String(prism.getParam("info_panel", "layout", "GlassCardRight"))
        const idx = layoutModel.findIndex(x => x.value === lay)
        layoutCombo.currentIndex = idx >= 0 ? idx : 0
        glassBgSw.checked = Boolean(prism.getParam("info_panel", "glass_card_bg", true))
        titleSw.checked = Boolean(prism.getParam("info_panel", "show_title", true))
        artistSw.checked = Boolean(prism.getParam("info_panel", "show_artist", true))
        albumSw.checked = Boolean(prism.getParam("info_panel", "show_album", true))
        badgeSw.checked = Boolean(prism.getParam("info_panel", "show_badge", true))
        progressSw.checked = Boolean(prism.getParam("info_panel", "show_progress", true))
        lyricsSw.checked = Boolean(prism.getParam("info_panel", "show_lyrics", true))
        karaokeSw.checked = Boolean(prism.getParam("info_panel", "karaoke_wipe", true))
        transSw.checked = Boolean(prism.getParam("info_panel", "show_translation", true))
        titleOv.text = String(prism.getParam("info_panel", "title_override", ""))
        artistOv.text = String(prism.getParam("info_panel", "artist_override", ""))
        albumOv.text = String(prism.getParam("info_panel", "album_override", ""))
        badgeOv.text = String(prism.getParam("info_panel", "badge_override", ""))
        accentColor.color = prism.getColorParam("info_panel", "accent_color", "#52d1ff")
        textColor.color = prism.getColorParam("info_panel", "text_color", "#ffffff")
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

        FormCard.FormHeader { title: "曲目信息排版布局" }
        KdeFormCard {
            FormCard.FormSwitchDelegate {
                id: enabledSw
                text: "显示曲目信息与歌词层"
                onToggled: if (!root._syncing) prism.setParam("info_panel", "enabled", checked)
            }

            FormCard.FormComboBoxDelegate {
                id: layoutCombo
                text: "排版风格"
                textRole: "text"
                valueRole: "value"
                model: root.layoutModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("info_panel", "layout", root.layoutModel[i].value)
                }
            }

            FormCard.FormSwitchDelegate {
                id: glassBgSw
                text: "启用毛玻璃信息卡片底板"
                onToggled: if (!root._syncing) prism.setParam("info_panel", "glass_card_bg", checked)
            }

            PrismSliderRow { label: "卡片不透明度"; section: "info_panel"; paramKey: "glass_opacity"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.40; decimals: 2 }
        }

        FormCard.FormHeader { title: "显示要素与逐字同步歌词" }
        KdeFormCard {
            FormCard.FormSwitchDelegate { id: titleSw; text: "显示曲目标题"; onToggled: if (!root._syncing) prism.setParam("info_panel", "show_title", checked) }
            FormCard.FormSwitchDelegate { id: artistSw; text: "显示歌手名"; onToggled: if (!root._syncing) prism.setParam("info_panel", "show_artist", checked) }
            FormCard.FormSwitchDelegate { id: albumSw; text: "显示专辑名"; onToggled: if (!root._syncing) prism.setParam("info_panel", "show_album", checked) }
            FormCard.FormSwitchDelegate { id: badgeSw; text: "显示音频格式徽标 (Hi-Res / FLAC)"; onToggled: if (!root._syncing) prism.setParam("info_panel", "show_badge", checked) }
            FormCard.FormSwitchDelegate { id: progressSw; text: "显示播放进度条"; onToggled: if (!root._syncing) prism.setParam("info_panel", "show_progress", checked) }
            FormCard.FormSwitchDelegate { id: lyricsSw; text: "渲染实时同步歌词"; onToggled: if (!root._syncing) prism.setParam("info_panel", "show_lyrics", checked) }
            FormCard.FormSwitchDelegate { id: karaokeSw; text: "像素级逐字卡拉 OK 扫光"; onToggled: if (!root._syncing) prism.setParam("info_panel", "karaoke_wipe", checked) }
            FormCard.FormSwitchDelegate { id: transSw; text: "显示双语翻译副行"; onToggled: if (!root._syncing) prism.setParam("info_panel", "show_translation", checked) }
            PrismSliderRow { label: "歌词时间偏移"; description: "正值提前，负值延后"; section: "info_panel"; paramKey: "lyric_offset_sec"; from: -5.0; to: 5.0; quantStep: 0.05; defaultValue: 0.0; decimals: 2; suffix: " s" }
        }

        FormCard.FormHeader { title: "自定义覆盖文本与配色" }
        KdeFormCard {
            FormCard.FormTextFieldDelegate {
                id: titleOv
                label: "标题覆盖"
                placeholderText: "留空则自动读取音频标签"
                onTextEdited: if (!root._syncing) prism.setParam("info_panel", "title_override", text)
            }
            FormCard.FormTextFieldDelegate {
                id: artistOv
                label: "歌手覆盖"
                placeholderText: "留空则自动读取音频标签"
                onTextEdited: if (!root._syncing) prism.setParam("info_panel", "artist_override", text)
            }
            FormCard.FormTextFieldDelegate {
                id: albumOv
                label: "专辑覆盖"
                placeholderText: "留空则自动读取音频标签"
                onTextEdited: if (!root._syncing) prism.setParam("info_panel", "album_override", text)
            }
            FormCard.FormTextFieldDelegate {
                id: badgeOv
                label: "徽标覆盖"
                placeholderText: "例如 Hi-Res 24bit / 96kHz"
                onTextEdited: if (!root._syncing) prism.setParam("info_panel", "badge_override", text)
            }
            FormCard.FormColorDelegate {
                id: accentColor
                text: "界面强调色"
                onColorChanged: if (!root._syncing) prism.setColorParam("info_panel", "accent_color", color)
            }
            FormCard.FormColorDelegate {
                id: textColor
                text: "正文文字色"
                onColorChanged: if (!root._syncing) prism.setColorParam("info_panel", "text_color", color)
            }
        }

        Item { Layout.preferredHeight: Kirigami.Units.largeSpacing * 2 }
    }
}
