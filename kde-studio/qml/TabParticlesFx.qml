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

    readonly property var mirrorModel: [
        { text: "无镜像 (None)", value: "None" },
        { text: "水平镜像 (Horizontal)", value: "Horizontal" },
        { text: "垂直镜像 (Vertical)", value: "Vertical" },
        { text: "四象限万花筒 (Quad)", value: "Quad" }
    ]

    function syncAll() {
        _syncing = true
        partEnabledSw.checked = Boolean(prism.getParam("particles", "enabled", true))
        partFromColor.color = prism.getColorParam("particles", "color_from", "#ffffff")
        partToColor.color = prism.getColorParam("particles", "color_to", "#70c8ff")

        const mm = String(prism.getParam("postfx", "mirror_mode", "None"))
        const mi = mirrorModel.findIndex(x => x.value === mm)
        mirrorCombo.currentIndex = mi >= 0 ? mi : 0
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

        FormCard.FormHeader { title: "2D / 3D 粒子场系统" }
        KdeFormCard {
            FormCard.FormSwitchDelegate {
                id: partEnabledSw
                text: "启用粒子场"
                onToggled: if (!root._syncing) prism.setParam("particles", "enabled", checked)
            }

            PrismSliderRow { label: "粒子数量"; section: "particles"; paramKey: "count"; from: 0; to: 500; quantStep: 1; defaultValue: 120; integerMode: true }
            PrismSliderRow { label: "3D 纵深视差"; section: "particles"; paramKey: "depth_3d"; from: 0.0; to: 3.5; quantStep: 0.05; defaultValue: 1.5; decimals: 2 }
            PrismSliderRow { label: "流动速度"; section: "particles"; paramKey: "speed"; from: 0.0; to: 3.0; quantStep: 0.02; defaultValue: 0.30; decimals: 2 }
            PrismSliderRow { label: "鼓点喷射加速"; section: "particles"; paramKey: "beat_boost"; from: 0.0; to: 2.5; quantStep: 0.02; defaultValue: 0.70; decimals: 2 }
            PrismSliderRow { label: "旋涡旋转强度"; section: "particles"; paramKey: "vortex"; from: -1.5; to: 1.5; quantStep: 0.02; defaultValue: 0.15; decimals: 2 }
            PrismSliderRow { label: "粒子尺寸"; section: "particles"; paramKey: "size"; from: 0.2; to: 3.5; quantStep: 0.02; defaultValue: 1.0; decimals: 2 }
            PrismSliderRow { label: "星轨拖尾长度"; section: "particles"; paramKey: "trail"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.25; decimals: 2 }
            PrismSliderRow { label: "粒子不透明度"; section: "particles"; paramKey: "opacity"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.75; decimals: 2 }

            FormCard.FormColorDelegate {
                id: partFromColor
                text: "粒子主色"
                onColorChanged: if (!root._syncing) prism.setColorParam("particles", "color_from", color)
            }
            FormCard.FormColorDelegate {
                id: partToColor
                text: "粒子副色"
                onColorChanged: if (!root._syncing) prism.setColorParam("particles", "color_to", color)
            }
        }

        FormCard.FormHeader { title: "GPU 后期特效 (PostFX)" }
        KdeFormCard {
            PrismSliderRow { label: "辉光泛光 Bloom"; section: "postfx"; paramKey: "bloom_strength"; from: 0.0; to: 1.8; quantStep: 0.01; defaultValue: 0.35; decimals: 2 }
            PrismSliderRow { label: "泛光高光阈值"; section: "postfx"; paramKey: "bloom_threshold"; from: 0.1; to: 1.2; quantStep: 0.01; defaultValue: 0.72; decimals: 2 }
            PrismSliderRow { label: "静态 RGB 色散"; section: "postfx"; paramKey: "rgb_split_amount"; from: 0.0; to: 1.0; quantStep: 0.005; defaultValue: 0.0; decimals: 3 }
            PrismSliderRow { label: "底鼓 RGB 色散爆发"; section: "postfx"; paramKey: "rgb_split_beat_react"; from: 0.0; to: 1.5; quantStep: 0.01; defaultValue: 0.25; decimals: 2 }
            PrismSliderRow { label: "径向动态模糊"; section: "postfx"; paramKey: "motion_blur_amount"; from: 0.0; to: 0.9; quantStep: 0.01; defaultValue: 0.0; decimals: 2 }

            FormCard.FormComboBoxDelegate {
                id: mirrorCombo
                text: "画面对称镜像"
                textRole: "text"
                valueRole: "value"
                model: root.mirrorModel
                onActivated: function(i) {
                    if (!root._syncing) prism.setParam("postfx", "mirror_mode", root.mirrorModel[i].value)
                }
            }

            PrismSliderRow { label: "镜头暗角 Vignette"; section: "postfx"; paramKey: "vignette"; from: 0.0; to: 1.0; quantStep: 0.01; defaultValue: 0.28; decimals: 2 }
            PrismSliderRow { label: "胶片颗粒质感"; section: "postfx"; paramKey: "film_grain"; from: 0.0; to: 0.35; quantStep: 0.005; defaultValue: 0.02; decimals: 3 }
            PrismSliderRow { label: "全局画面曝光"; section: "postfx"; paramKey: "exposure"; from: 0.4; to: 2.0; quantStep: 0.01; defaultValue: 1.0; decimals: 2; suffix: "x" }
        }

        Item { Layout.preferredHeight: Kirigami.Units.largeSpacing * 2 }
    }
}
