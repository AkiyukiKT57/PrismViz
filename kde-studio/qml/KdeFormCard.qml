import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard

FormCard.FormCard {
    id: root
    Layout.fillWidth: true
    autoSeparators: true
    // Keep cardWidthRestricted true inside side inspector so cards always render with authentic KDE rounded borders
    maximumWidth: Math.min(Kirigami.Units.gridUnit * 30, Math.max(180, width - Kirigami.Units.largeSpacing * 2))
}
