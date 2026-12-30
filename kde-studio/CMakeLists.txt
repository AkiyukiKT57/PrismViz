cmake_minimum_required(VERSION 3.22)
project(PrismVizKde VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

find_package(Qt6 6.5 REQUIRED COMPONENTS
    Core
    Gui
    Widgets
    Qml
    Quick
    QuickControls2
)

find_package(KF6CoreAddons 6.0 REQUIRED)
find_package(KF6ColorScheme 6.0 REQUIRED)
find_package(KF6IconThemes 6.0 REQUIRED)

qt_standard_project_setup(REQUIRES 6.5)

set(PRISM_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/..")
set(PRISM_FFI_INCLUDE "${PRISM_ROOT}/crates/prism-ffi/include")
set(PRISM_FFI_LIB_DIR "${PRISM_ROOT}/bin" CACHE PATH "Directory containing libprism_ffi.so")

find_library(PRISM_FFI_LIBRARY
    NAMES prism_ffi
    HINTS
        "${PRISM_FFI_LIB_DIR}"
        "/tmp/prismviz-target/release"
        "${PRISM_ROOT}/target/release"
    REQUIRED
)

qt_add_executable(prism-kde
    src/main.cpp
    src/PrismBridge.h
    src/PrismBridge.cpp
    src/PresetThumbProvider.h
    src/PresetThumbProvider.cpp
    src/PrismViewportItem.h
    src/PrismViewportItem.cpp
    src/WaveformItem.h
    src/WaveformItem.cpp
    src/PrismController.h
    src/PrismController.cpp
)

qt_add_qml_module(prism-kde
    URI org.prismviz.kde
    VERSION 1.0
    QML_FILES
        qml/Main.qml
        qml/LeftSidebar.qml
        qml/TransportBar.qml
        qml/InspectorPanel.qml
        qml/KdeFormCard.qml
        qml/PrismSliderRow.qml
        qml/TabStage3D.qml
        qml/TabBackground.qml
        qml/TabInfoLyrics.qml
        qml/TabSpectrumDsp.qml
        qml/TabParticlesFx.qml
        qml/TabExport.qml
)

target_include_directories(prism-kde PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/src"
    "${PRISM_FFI_INCLUDE}"
)

target_link_libraries(prism-kde PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Widgets
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    KF6::CoreAddons
    KF6::ColorScheme
    KF6::IconThemes
    "${PRISM_FFI_LIBRARY}"
)

get_filename_component(PRISM_FFI_RESOLVED_DIR "${PRISM_FFI_LIBRARY}" DIRECTORY)

set_target_properties(prism-kde PROPERTIES
    BUILD_RPATH "$ORIGIN;${PRISM_FFI_RESOLVED_DIR};${PRISM_ROOT}/bin"
    INSTALL_RPATH "$ORIGIN"
)
