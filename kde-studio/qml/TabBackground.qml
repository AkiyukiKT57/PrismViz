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

    readonly property var modeModel: [
        { text: "自定义图片 (CustomImage)", value: "CustomImage" },
        { text: "封面高斯模糊 (CoverBlur)", value: "CoverBlur" },
        { text: "流体极光网格 (FluidMesh)", value: "FluidMesh" }
    ]

    readonly property var fitModel: [
        { text: "裁切铺满 (FillCrop)", value: "FillCrop" },
        { text: "流光扩图 (AmbientGlow · 非匹配比例推荐)", value: "AmbientGlow" },
        { text: "柔焦扩图 (SoftMirror)", value: "SoftMirror" }
    ]

    readonly property bool isFluidMode: modeCombo.currentIndex === 2
    readonly property string currentFit: fitModel[Math.max(0, fitCombo.currentIndex)].value

    function syncAll() {
        _syncing = true
        const m = String(prism.getParam("background", "mode", "CoverBlur"))
        const idx = modeModel.findIndex(x => x.value === m)
        modeCombo.currentIndex = idx >= 0 ? idx : 1

        const f = String(prism.getParam("background", "fit_mode", "FillCrop"))
        const fIdx = fitModel.findIndex(x => x.value === f)
        fitCombo.currentIndex = fIdx >= 0 ? fIdx : 0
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

        FormCard.FormHeader { title: "背景模式与比例适配" }
        KdeFormCard {
            FormCard.FormComboBoxDelegate {
                id: modeCombo
                text: "背景渲染模式"
                textRole: "text"
                valueRole: "value"
                model: root.modeModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("background", "mode", root.modeModel[i].value)
                }
            }

            FormCard.FormComboBoxDelegate {
                id: fitCombo
                visible: !root.isFluidMode
                text: "非匹配比例适配"
                description: "当方形封面或竖图与画幅比例不一致时，可完整保留原图并向外延展流光"
                textRole: "text"
                valueRole: "value"
                model: root.fitModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("background", "fit_mode", root.fitModel[i].value)
                }
            }

            PrismSliderRow {
                visible: !root.isFluidMode && root.currentFit !== "FillCrop"
                label: "扩图羽化过渡"
                description: "控制原图边缘融入两侧/上下流光带的柔和宽度"
                section: "background"
                paramKey: "ambient_feather"
                from: 0.01
                to: 0.35
                quantStep: 0.005
                defaultValue: 0.10
                decimals: 3
            }

            PrismSliderRow {
                visible: !root.isFluidMode && root.currentFit === "AmbientGlow"
                label: "流光流动强度"
                description: "调节扩图区域的丝绸光浪、色彩提饱和与鼓点呼吸"
                section: "background"
                paramKey: "ambient_glow"
                from: 0.0
                to: 1.5
                quantStep: 0.02
                defaultValue: 0.78
                decimals: 2
            }
        }

        FormCard.FormHeader { title: "画面模糊与调色" }
        KdeFormCard {
            PrismSliderRow { label: "背景模糊强度"; description: "设为 0.00 可呈现全屏清晰壁纸或高清原图中心"; section: "background"; paramKey: "blur"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.45; decimals: 2 }
            PrismSliderRow { label: "画面亮度"; section: "background"; paramKey: "brightness"; from: 0.05; to: 1.6; quantStep: 0.01; defaultValue: 0.72; decimals: 2 }
            PrismSliderRow { label: "色彩饱和度"; section: "background"; paramKey: "saturation"; from: 0.0; to: 2.0; quantStep: 0.01; defaultValue: 1.05; decimals: 2 }
            PrismSliderRow { label: "底鼓呼吸缩放"; section: "background"; paramKey: "beat_zoom"; from: 0.0; to: 0.25; quantStep: 0.005; defaultValue: 0.04; decimals: 3 }
            PrismSliderRow { label: "流体 / 流光漂移速度"; section: "background"; paramKey: "drift_speed"; from: 0.0; to: 2.0; quantStep: 0.01; defaultValue: 0.25; decimals: 2 }
        }

        FormCard.FormHeader { title: "壁纸素材与封面自动取色" }
        KdeFormCard {
            FormCard.FormButtonDelegate {
                icon.name: "image-x-generic"
                text: "选择自定义背景壁纸…"
                description: "支持 PNG / JPG / WebP，非 16:9 图片可开启「流光扩图」无裁切填充"
                onClicked: prism.loadBackgroundDialog()
            }

            FormCard.FormButtonDelegate {
                icon.name: "edit-clear"
                text: "清除自定义背景图"
                description: "恢复使用当前音频内嵌或已载入的专辑封面"
                onClicked: prism.clearBackground()
            }

            FormCard.FormButtonDelegate {
                icon.name: "media-album-cover"
                text: "替换专辑封面…"
                description: "更新 3D 载体封面图并重新渲染左侧 8 款缩略图"
                onClicked: prism.loadCoverDialog()
            }

            FormCard.FormButtonDelegate {
                icon.name: "color-picker"
                text: "从专辑封面同步 4 主色"
                description: "自动将封面提取的氛围色写入流体背景、玻璃与频谱"
                onClicked: prism.syncPalette()
            }
        }

        Item { Layout.preferredHeight: Kirigami.Units.largeSpacing * 2 }
    }
}
