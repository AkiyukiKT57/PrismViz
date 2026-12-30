import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

QQC2.ScrollView {
    id: root
    clip: true
    QQC2.ScrollBar.horizontal.policy: QQC2.ScrollBar.AlwaysOff

    readonly property int exportWidth: widthSpin.value
    readonly property int exportHeight: heightSpin.value

    readonly property var codecModel: [
        { text: "H.264 硬件编码 (NVIDIA NVENC)", value: "H264Nvenc", defQ: 19, minQ: 1, maxQ: 51, nvenc: true, av1Soft: false, prores: false },
        { text: "H.265 硬件编码 (NVIDIA NVENC)", value: "HevcNvenc", defQ: 21, minQ: 1, maxQ: 51, nvenc: true, av1Soft: false, prores: false },
        { text: "AV1 硬件编码 (NVIDIA NVENC)", value: "Av1Nvenc", defQ: 23, minQ: 1, maxQ: 51, nvenc: true, av1Soft: false, prores: false },
        { text: "AV1 10-bit 软编 (SVT-AV1 · 推荐)", value: "LibSvtAv1", defQ: 26, minQ: 1, maxQ: 63, nvenc: false, av1Soft: true, prores: false },
        { text: "AV1 10-bit 软编 (libaom-av1)", value: "LibAomAv1", defQ: 28, minQ: 1, maxQ: 63, nvenc: false, av1Soft: true, prores: false },
        { text: "H.264 CPU 软编 (libx264)", value: "LibX264", defQ: 18, minQ: 0, maxQ: 51, nvenc: false, av1Soft: false, prores: false },
        { text: "H.265 CPU 软编 (libx265)", value: "LibX265", defQ: 20, minQ: 0, maxQ: 51, nvenc: false, av1Soft: false, prores: false },
        { text: "Apple ProRes 4444 (母版无损)", value: "ProRes4444", defQ: 18, minQ: 1, maxQ: 51, nvenc: false, av1Soft: false, prores: true }
    ]

    readonly property var rcModel: [
        { text: "恒定质量优先 (CQ / CRF)", value: "Quality" },
        { text: "目标码率控制 (Mbps)", value: "Bitrate" }
    ]

    readonly property var audioModeModel: [
        { text: "直接复制源音频流 (-c:a copy · 无损)", value: "StreamCopy" },
        { text: "AAC 320kbps（全平台兼容）", value: "Aac320k" },
        { text: "FLAC 无损音频重编码", value: "FlacLossless" },
        { text: "Opus 256kbps", value: "Opus256k" }
    ]

    readonly property var curCodec: codecModel[Math.max(0, codecCombo.currentIndex)]
    readonly property bool isQualityMode: rcCombo.currentIndex === 0

    function startExport() {
        prism.startExportDialog({
            width: widthSpin.value,
            height: heightSpin.value,
            fps: fpsSpin.value,
            codec: curCodec.value,
            rate_control: rcModel[Math.max(0, rcCombo.currentIndex)].value,
            quality: qualitySpin.value,
            bitrate_mbps: bitrateSpin.value,
            av1_speed_preset: av1PresetSpin.value,
            audio_mode: audioModeModel[Math.max(0, audioModeCombo.currentIndex)].value,
            use_range: useRangeSw.checked
        })
    }

    ColumnLayout {
        width: root.availableWidth
        spacing: 0

        FormCard.FormHeader { title: "分辨率预设与帧率" }
        KdeFormCard {
            FormCard.AbstractFormDelegate {
                background: null
                contentItem: GridLayout {
                    columns: 2
                    rowSpacing: Kirigami.Units.smallSpacing
                    columnSpacing: Kirigami.Units.smallSpacing

                    QQC2.Button { Layout.fillWidth: true; text: "1080p 16:9"; onClicked: { widthSpin.value = 1920; heightSpin.value = 1080 } }
                    QQC2.Button { Layout.fillWidth: true; text: "4K 16:9";    onClicked: { widthSpin.value = 3840; heightSpin.value = 2160 } }
                    QQC2.Button { Layout.fillWidth: true; text: "竖屏 9:16";  onClicked: { widthSpin.value = 1080; heightSpin.value = 1920 } }
                    QQC2.Button { Layout.fillWidth: true; text: "方形 1:1";   onClicked: { widthSpin.value = 1080; heightSpin.value = 1080 } }
                }
            }

            FormCard.FormSpinBoxDelegate {
                id: widthSpin
                label: "输出宽度 (px)"
                from: 128
                to: 7680
                stepSize: 2
                value: 1920
            }

            FormCard.FormSpinBoxDelegate {
                id: heightSpin
                label: "输出高度 (px)"
                from: 128
                to: 7680
                stepSize: 2
                value: 1080
            }

            FormCard.FormSpinBoxDelegate {
                id: fpsSpin
                label: "导出帧率 (FPS)"
                from: 15
                to: 120
                stepSize: 1
                value: 60
            }
        }

        FormCard.FormHeader { title: "视频编码器与音频流策略" }
        KdeFormCard {
            FormCard.FormComboBoxDelegate {
                id: codecCombo
                text: "视频编码器"
                textRole: "text"
                valueRole: "value"
                model: root.codecModel
                currentIndex: 0
                onActivated: function(i) {
                    const spec = root.codecModel[i]
                    qualitySpin.from = spec.minQ
                    qualitySpin.to = spec.maxQ
                    qualitySpin.value = spec.defQ
                    av1PresetSpin.to = (spec.value === "LibAomAv1") ? 8 : 13
                }
            }

            FormCard.FormComboBoxDelegate {
                id: rcCombo
                text: "码率控制模式"
                enabled: !root.curCodec.prores
                textRole: "text"
                valueRole: "value"
                model: root.rcModel
                currentIndex: 0
            }

            FormCard.FormSpinBoxDelegate {
                id: qualitySpin
                visible: !root.curCodec.prores && root.isQualityMode
                label: root.curCodec.nvenc ? "CQ 恒定质量" : "CRF 恒定质量"
                description: "数值越小画质越高、体积越大"
                from: 1
                to: 51
                value: 19
            }

            FormCard.FormSpinBoxDelegate {
                id: bitrateSpin
                visible: !root.curCodec.prores && !root.isQualityMode
                label: "目标视频码率 (Mbps)"
                from: 1
                to: 200
                value: 18
            }

            FormCard.FormSpinBoxDelegate {
                id: av1PresetSpin
                visible: root.curCodec.av1Soft
                label: root.curCodec.value === "LibAomAv1" ? "libaom cpu-used" : "SVT-AV1 速度预设"
                description: "数值越低压缩率越高（推荐 6）"
                from: 0
                to: 13
                value: 6
            }

            FormCard.FormComboBoxDelegate {
                id: audioModeCombo
                text: "音频封装策略"
                textRole: "text"
                valueRole: "value"
                model: root.audioModeModel
                currentIndex: 0
            }
        }

        FormCard.FormHeader { title: "导出范围与执行" }
        KdeFormCard {
            FormCard.FormSwitchDelegate {
                id: useRangeSw
                text: "仅导出时间轴选区 (In / Out)"
                description: {
                    if (checked && prism.rangeActive && prism.rangeOutSec > prism.rangeInSec + 0.19) {
                        return "选区：" + prism.formatTime(prism.rangeInSec) + " → " + prism.formatTime(prism.rangeOutSec)
                            + "（时长 " + (prism.rangeOutSec - prism.rangeInSec).toFixed(1) + " s）"
                    }
                    if (prism.rangeActive && prism.rangeOutSec > prism.rangeInSec + 0.19) {
                        return "未启用 · 可用选区 " + prism.formatTime(prism.rangeInSec) + " → " + prism.formatTime(prism.rangeOutSec)
                    }
                    return "当前将导出整首曲目（" + prism.formatTime(prism.durationSec) + "）"
                }
            }

            FormCard.AbstractFormDelegate {
                background: null
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing * 2

                    QQC2.Button {
                        Layout.fillWidth: true
                        highlighted: true
                        enabled: !prism.exportRunning
                        icon.name: "document-export"
                        text: prism.exportRunning ? "正在后台渲染导出…" : "开始离线渲染导出视频…"
                        onClicked: root.startExport()
                    }

                    QQC2.Button {
                        Layout.fillWidth: true
                        enabled: prism.exportRunning && !prism.exportCancelling
                        icon.name: "process-stop"
                        text: prism.exportCancelling ? "正在终止导出…" : "强制终止导出"
                        onClicked: prism.cancelExport()
                    }

                    QQC2.Label {
                        Layout.fillWidth: true
                        text: "终止策略：MP4/MOV 立即中止并删除未完成文件；MKV 安全封装并保留已导出片段"
                        font.pointSize: Math.max(7.5, Kirigami.Theme.smallFont.pointSize - 0.5)
                        color: Kirigami.Theme.disabledTextColor
                        wrapMode: Text.Wrap
                    }

                    QQC2.Button {
                        Layout.fillWidth: true
                        icon.name: "camera-photo"
                        text: "保存当前帧高清 PNG 快照 (" + widthSpin.value + "×" + heightSpin.value + ")"
                        onClicked: prism.saveSnapshotDialog(widthSpin.value, heightSpin.value)
                    }

                    QQC2.ProgressBar {
                        Layout.fillWidth: true
                        visible: prism.exportRunning || prism.exportTotalFrames > 0
                        indeterminate: prism.exportRunning && prism.exportTotalFrames <= 0
                        from: 0.0
                        to: 1.0
                        value: prism.exportProgressRatio
                    }

                    QQC2.Label {
                        Layout.fillWidth: true
                        text: "状态：" + prism.exportStatusText
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        color: Kirigami.Theme.disabledTextColor
                        wrapMode: Text.Wrap
                    }
                }
            }
        }

        Item { Layout.preferredHeight: Kirigami.Units.largeSpacing * 2 }
    }
}
