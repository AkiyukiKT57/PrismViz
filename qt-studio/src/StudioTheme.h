#pragma once

#include <QColor>
#include <QPalette>
#include <QString>

namespace PrismTheme {

inline constexpr const char* kCanvasBg       = "#0f1117";
inline constexpr const char* kPanelBg        = "#161922";
inline constexpr const char* kElevatedBg     = "#1c202c";
inline constexpr const char* kCardBg         = "#181c27";
inline constexpr const char* kHoverBg        = "#232838";
inline constexpr const char* kBorder         = "#272d3d";
inline constexpr const char* kBorderStrong   = "#353d52";
inline constexpr const char* kTextPrimary    = "#eef2ff";
inline constexpr const char* kTextSecondary  = "#9aa5bd";
inline constexpr const char* kTextMuted      = "#67728a";
inline constexpr const char* kAccent         = "#38bdf8";
inline constexpr const char* kAccentHover    = "#7dd3fc";
inline constexpr const char* kAccentPressed  = "#0284c7";
inline constexpr const char* kAccentSoft     = "rgba(56, 189, 248, 0.14)";
inline constexpr const char* kWarm           = "#f97316";
inline constexpr const char* kWarmHover      = "#fb923c";
inline constexpr const char* kWarmPressed    = "#ea580c";
inline constexpr const char* kSuccess        = "#34d399";
inline constexpr const char* kDanger         = "#fb7185";

inline QPalette buildDarkPalette() {
    QPalette pal;
    pal.setColor(QPalette::Window, QColor(kCanvasBg));
    pal.setColor(QPalette::WindowText, QColor(kTextPrimary));
    pal.setColor(QPalette::Base, QColor(kPanelBg));
    pal.setColor(QPalette::AlternateBase, QColor(kElevatedBg));
    pal.setColor(QPalette::ToolTipBase, QColor("#1f2433"));
    pal.setColor(QPalette::ToolTipText, QColor(kTextPrimary));
    pal.setColor(QPalette::Text, QColor(kTextPrimary));
    pal.setColor(QPalette::Button, QColor(kElevatedBg));
    pal.setColor(QPalette::ButtonText, QColor(kTextPrimary));
    pal.setColor(QPalette::BrightText, QColor("#ffffff"));
    pal.setColor(QPalette::Link, QColor(kAccent));
    pal.setColor(QPalette::Highlight, QColor(kAccent));
    pal.setColor(QPalette::HighlightedText, QColor("#06131f"));
    pal.setColor(QPalette::PlaceholderText, QColor(kTextMuted));
    pal.setColor(QPalette::Disabled, QPalette::Text, QColor(kTextMuted));
    pal.setColor(QPalette::Disabled, QPalette::ButtonText, QColor(kTextMuted));
    pal.setColor(QPalette::Disabled, QPalette::WindowText, QColor(kTextMuted));
    return pal;
}

inline QString buildStyleSheet() {
    return QStringLiteral(R"QSS(
* {
    font-family: "Noto Sans CJK SC", "Source Han Sans SC", "MiSans", "Inter", "Segoe UI", sans-serif;
    font-size: 12.5px;
    color: #eef2ff;
    outline: none;
}

QMainWindow, QDialog {
    background-color: #0f1117;
}

/* ---- Toolbar ---- */
QToolBar#studioToolBar {
    background-color: #141720;
    border-bottom: 1px solid #272d3d;
    spacing: 5px;
    padding: 5px 10px;
}

QToolBar#studioToolBar::separator {
    background-color: #272d3d;
    width: 1px;
    margin: 5px 6px;
}

QToolBar#studioToolBar QToolButton {
    background-color: #1c202c;
    border: 1px solid #272d3d;
    border-radius: 6px;
    padding: 5px 10px;
    color: #dbe4f7;
    font-size: 12px;
    font-weight: 500;
}

QToolBar#studioToolBar QToolButton:hover {
    background-color: #252b3b;
    border-color: #38bdf8;
    color: #ffffff;
}

QToolBar#studioToolBar QToolButton:pressed {
    background-color: #183047;
    border-color: #38bdf8;
}

QToolBar#studioToolBar QToolButton:checked {
    background-color: rgba(56, 189, 248, 0.18);
    border-color: #38bdf8;
    color: #7dd3fc;
}

QToolBar#studioToolBar QToolButton#exportToolbarBtn {
    background-color: #ea580c;
    border-color: #f97316;
    color: #ffffff;
    font-weight: 600;
    padding: 5px 13px;
}

QToolBar#studioToolBar QToolButton#exportToolbarBtn:hover {
    background-color: #f97316;
    border-color: #fdba74;
}

QToolBar#studioToolBar QToolButton#exportToolbarBtn:pressed {
    background-color: #c2410c;
}

/* ---- Splitter ---- */
QSplitter::handle {
    background-color: #0b0d12;
}
QSplitter::handle:horizontal {
    width: 4px;
    border-left: 1px solid #1f2433;
    border-right: 1px solid #1f2433;
}
QSplitter::handle:horizontal:hover {
    background-color: #38bdf8;
}
QSplitter::handle:vertical {
    height: 4px;
    border-top: 1px solid #1f2433;
    border-bottom: 1px solid #1f2433;
}
QSplitter::handle:vertical:hover {
    background-color: #38bdf8;
}

/* ---- Panels ---- */
QWidget#sidePanel {
    background-color: #161922;
}

QWidget#centerPanel {
    background-color: #0f1117;
}

QFrame#transportBar {
    background-color: #161922;
    border-top: 1px solid #272d3d;
    border-bottom: 1px solid #272d3d;
}

QFrame#panelCard {
    background-color: #1a1e2a;
    border: 1px solid #272d3d;
    border-radius: 8px;
}

QFrame#sectionBox {
    background-color: #1b202d;
    border: 1px solid #252b3b;
    border-radius: 8px;
}

QLabel#sectionTitle {
    color: #7dd3fc;
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.5px;
    padding: 0px 0px 2px 0px;
}

QLabel#panelHeader {
    color: #eef2ff;
    font-size: 12.5px;
    font-weight: 700;
}

QLabel#mutedLabel {
    color: #9aa5bd;
    font-size: 11.5px;
}

QLabel#timecodeLabel {
    font-family: "JetBrains Mono", "Cascadia Mono", "Noto Sans Mono", monospace;
    font-size: 12.5px;
    font-weight: 600;
    color: #e2e8f0;
    padding: 2px 8px;
    background-color: #0f1117;
    border: 1px solid #272d3d;
    border-radius: 6px;
}

QLabel#brandBadge {
    color: #38bdf8;
    font-size: 14px;
    font-weight: 800;
    letter-spacing: 1px;
    padding: 0px 8px 0px 2px;
}

QLabel#statusPill {
    color: #9aa5bd;
    font-size: 11.5px;
    padding: 2px 8px;
    background-color: #1c202c;
    border: 1px solid #272d3d;
    border-radius: 10px;
}

/* ---- Buttons ---- */
QPushButton {
    background-color: #202534;
    border: 1px solid #2f364a;
    border-radius: 6px;
    padding: 5px 11px;
    color: #e5eaf5;
    font-size: 12px;
    font-weight: 500;
}

QPushButton:hover {
    background-color: #2a3144;
    border-color: #465170;
    color: #ffffff;
}

QPushButton:pressed {
    background-color: #1b202d;
}

QPushButton:disabled {
    background-color: #181b25;
    border-color: #232836;
    color: #566075;
}

QPushButton#primaryBtn {
    background-color: #0284c7;
    border: 1px solid #38bdf8;
    color: #ffffff;
    font-weight: 600;
}

QPushButton#primaryBtn:hover {
    background-color: #0ea5e9;
    border-color: #7dd3fc;
}

QPushButton#primaryBtn:pressed {
    background-color: #0369a1;
}

QPushButton#exportBtn {
    background-color: #ea580c;
    border: 1px solid #f97316;
    color: #ffffff;
    font-weight: 700;
    padding: 7px 14px;
    border-radius: 7px;
}

QPushButton#exportBtn:hover {
    background-color: #f97316;
    border-color: #fdba74;
}

QPushButton#exportBtn:pressed {
    background-color: #c2410c;
}

QPushButton#exportBtn:disabled {
    background-color: #43281d;
    border-color: #6b3b27;
    color: #9e7b6a;
}

QPushButton#playBtn {
    background-color: #0ea5e9;
    border: 1px solid #38bdf8;
    color: #04131e;
    font-weight: 800;
    font-size: 13px;
    border-radius: 16px;
    min-width: 34px;
    max-width: 34px;
    min-height: 32px;
    max-height: 32px;
    padding: 0px;
}

QPushButton#playBtn:hover {
    background-color: #38bdf8;
}

QPushButton#playBtn:pressed {
    background-color: #0284c7;
}

QPushButton#ghostBtn {
    background-color: transparent;
    border: 1px solid #272d3d;
    color: #9aa5bd;
    padding: 4px 8px;
    border-radius: 5px;
    font-size: 11.5px;
}

QPushButton#ghostBtn:hover {
    background-color: #232838;
    border-color: #38bdf8;
    color: #eef2ff;
}

QPushButton#resetBtn {
    background-color: transparent;
    border: 1px solid transparent;
    border-radius: 4px;
    color: #67728a;
    font-size: 12px;
    padding: 0px;
    min-width: 20px;
    max-width: 20px;
    min-height: 20px;
    max-height: 20px;
}

QPushButton#resetBtn:hover {
    background-color: #272d3d;
    color: #38bdf8;
}

QPushButton#segBtn {
    background-color: #1c202c;
    border: 1px solid #272d3d;
    border-radius: 11px;
    padding: 3px 10px;
    font-size: 11.5px;
    font-weight: 600;
    color: #9aa5bd;
}

QPushButton#segBtn:hover {
    color: #eef2ff;
    border-color: #3f4a63;
}

QPushButton#segBtn:checked {
    background-color: rgba(56, 189, 248, 0.20);
    border-color: #38bdf8;
    color: #7dd3fc;
}

QPushButton#presetChip {
    background-color: #202636;
    border: 1px solid #2e364c;
    border-radius: 6px;
    padding: 4px 7px;
    font-size: 11px;
    color: #cbd5e1;
}

QPushButton#presetChip:hover {
    border-color: #38bdf8;
    color: #ffffff;
    background-color: #1e2d40;
}

/* ---- Segmented Pill Tabs ---- */
QTabWidget::pane {
    border: none;
    border-top: 1px solid #272d3d;
    background-color: #161922;
    top: 0px;
}

QTabBar {
    background-color: #13161e;
    qproperty-drawBase: 0;
}

QTabBar::tab {
    background-color: transparent;
    color: #8c98b0;
    border: 1px solid transparent;
    border-radius: 10px;
    padding: 5px 5px;
    margin: 5px 2px;
    font-size: 11.5px;
    font-weight: 600;
    min-width: 36px;
}

QTabBar::tab:hover {
    background-color: #1e2330;
    color: #e2e8f0;
}

QTabBar::tab:selected {
    background-color: rgba(56, 189, 248, 0.18);
    border: 1px solid rgba(56, 189, 248, 0.55);
    color: #7dd3fc;
}

/* ---- Sliders ---- */
QSlider::groove:horizontal {
    height: 4px;
    border-radius: 2px;
    background: #2b3244;
}

QSlider::sub-page:horizontal {
    height: 4px;
    border-radius: 2px;
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #0284c7, stop:1 #38bdf8);
}

QSlider::add-page:horizontal {
    height: 4px;
    border-radius: 2px;
    background: #2b3244;
}

QSlider::handle:horizontal {
    width: 12px;
    height: 12px;
    margin: -4px 0;
    border-radius: 6px;
    background: #eef2ff;
    border: 2px solid #38bdf8;
}

QSlider::handle:horizontal:hover {
    background: #ffffff;
    border: 2px solid #7dd3fc;
}

QSlider::handle:horizontal:pressed {
    background: #38bdf8;
}

/* ---- Inputs ---- */
QLineEdit, QComboBox, QSpinBox, QDoubleSpinBox {
    background-color: #12151e;
    border: 1px solid #2b3245;
    border-radius: 5px;
    padding: 3px 7px;
    color: #eef2ff;
    selection-background-color: #0284c7;
    selection-color: #ffffff;
    min-height: 20px;
}

QLineEdit:hover, QComboBox:hover, QSpinBox:hover, QDoubleSpinBox:hover {
    border-color: #414c69;
}

QLineEdit:focus, QComboBox:focus, QSpinBox:focus, QDoubleSpinBox:focus {
    border-color: #38bdf8;
    background-color: #141824;
}

QComboBox::drop-down {
    border: none;
    width: 18px;
}

QComboBox::down-arrow {
    image: none;
    border-left: 4px solid transparent;
    border-right: 4px solid transparent;
    border-top: 5px solid #9aa5bd;
    margin-right: 6px;
}

QComboBox QAbstractItemView {
    background-color: #1a1e2a;
    border: 1px solid #353d52;
    border-radius: 6px;
    padding: 4px;
    selection-background-color: rgba(56, 189, 248, 0.25);
    selection-color: #ffffff;
    outline: none;
}

QSpinBox::up-button, QSpinBox::down-button,
QDoubleSpinBox::up-button, QDoubleSpinBox::down-button {
    width: 14px;
    border: none;
    background: transparent;
}

/* ---- CheckBox ---- */
QCheckBox {
    spacing: 7px;
    color: #dbe4f7;
    font-size: 12px;
}

QCheckBox::indicator {
    width: 15px;
    height: 15px;
    border-radius: 4px;
    border: 1px solid #3d465e;
    background-color: #12151e;
}

QCheckBox::indicator:hover {
    border-color: #38bdf8;
}

QCheckBox::indicator:checked {
    background-color: #0ea5e9;
    border-color: #38bdf8;
}

/* ---- Lists ---- */
QListWidget {
    background-color: #12151e;
    border: 1px solid #242a3a;
    border-radius: 7px;
    padding: 4px;
    outline: none;
}

QListWidget::item {
    border-radius: 6px;
    padding: 5px 6px;
    margin: 1px 0px;
}

QListWidget::item:hover {
    background-color: #1e2331;
}

QListWidget::item:selected {
    background-color: rgba(56, 189, 248, 0.16);
    border: 1px solid rgba(56, 189, 248, 0.45);
}

/* ---- ProgressBar ---- */
QProgressBar {
    background-color: #12151e;
    border: 1px solid #272d3d;
    border-radius: 6px;
    text-align: center;
    color: #e2e8f0;
    font-size: 11px;
    min-height: 18px;
}

QProgressBar::chunk {
    border-radius: 5px;
    background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #0284c7, stop:0.6 #38bdf8, stop:1 #34d399);
}

/* ---- ScrollArea & ScrollBars ---- */
QScrollArea {
    border: none;
    background-color: transparent;
}

QScrollArea > QWidget > QWidget {
    background-color: transparent;
}

QScrollBar:vertical {
    background: transparent;
    width: 7px;
    margin: 2px 1px;
}

QScrollBar::handle:vertical {
    background: #2f374b;
    border-radius: 3px;
    min-height: 28px;
}

QScrollBar::handle:vertical:hover {
    background: #475370;
}

QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical,
QScrollBar::add-page:vertical, QScrollBar::sub-page:vertical {
    background: none;
    height: 0px;
}

QScrollBar:horizontal {
    background: transparent;
    height: 7px;
    margin: 1px 2px;
}

QScrollBar::handle:horizontal {
    background: #2f374b;
    border-radius: 3px;
    min-width: 28px;
}

QScrollBar::handle:horizontal:hover {
    background: #475370;
}

QScrollBar::add-line:horizontal, QScrollBar::sub-line:horizontal,
QScrollBar::add-page:horizontal, QScrollBar::sub-page:horizontal {
    background: none;
    width: 0px;
}

/* ---- StatusBar & ToolTip ---- */
QStatusBar {
    background-color: #13161e;
    border-top: 1px solid #242a3a;
    color: #9aa5bd;
    font-size: 11.5px;
}

QToolTip {
    background-color: #1e2433;
    border: 1px solid #38bdf8;
    border-radius: 5px;
    color: #eef2ff;
    padding: 4px 8px;
    font-size: 11.5px;
}
)QSS");
}

} // namespace PrismTheme
