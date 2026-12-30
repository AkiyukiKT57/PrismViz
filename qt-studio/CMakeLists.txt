cmake_minimum_required(VERSION 3.21)
project(prism-studio LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_AUTOUIC ON)

set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

find_package(Qt6 6.2 REQUIRED COMPONENTS Core Gui Widgets)

set(PRISM_FFI_INCLUDE_DIR "${CMAKE_CURRENT_SOURCE_DIR}/../crates/prism-ffi/include")
set(PRISM_FFI_LIB_DIR "" CACHE PATH "Optional override directory containing libprism_ffi.so")

set(_PRISM_SEARCH_HINTS
    "${CMAKE_CURRENT_SOURCE_DIR}/../bin"
    "/tmp/prismviz-target/release"
)
if(PRISM_FFI_LIB_DIR)
    list(PREPEND _PRISM_SEARCH_HINTS "${PRISM_FFI_LIB_DIR}")
endif()

find_library(PRISM_FFI_LIB
    NAMES prism_ffi libprism_ffi.so
    HINTS ${_PRISM_SEARCH_HINTS}
    NO_DEFAULT_PATH
)

if(PRISM_FFI_LIB)
    get_filename_component(_PRISM_FOUND_DIR "${PRISM_FFI_LIB}" DIRECTORY)
    message(STATUS "Found libprism_ffi: ${PRISM_FFI_LIB}")
else()
    message(WARNING
        "libprism_ffi.so not found in: ${_PRISM_SEARCH_HINTS}. "
        "Object compilation target 'prism_studio_objs' is still available; "
        "re-run CMake after building prism-ffi (or pass -DPRISM_FFI_LIB_DIR=...)."
    )
endif()

set(PRISM_STUDIO_CORE_SOURCES
    src/StudioTheme.h
    src/PrismBridge.h
    src/PrismBridge.cpp
    src/PreviewWidget.h
    src/PreviewWidget.cpp
    src/WaveformTimeline.h
    src/WaveformTimeline.cpp
    src/PresetLyricsPanel.h
    src/PresetLyricsPanel.cpp
    src/InspectorPanel.h
    src/InspectorPanel.cpp
    src/MainWindow.h
    src/MainWindow.cpp
)

add_library(prism_studio_objs OBJECT ${PRISM_STUDIO_CORE_SOURCES})
target_include_directories(prism_studio_objs PUBLIC
    "${CMAKE_CURRENT_SOURCE_DIR}/src"
    "${PRISM_FFI_INCLUDE_DIR}"
)
target_link_libraries(prism_studio_objs PUBLIC
    Qt6::Core
    Qt6::Gui
    Qt6::Widgets
)
target_compile_options(prism_studio_objs PRIVATE
    -Wall -Wextra -Wpedantic -Wno-unused-parameter
)

add_executable(prism-studio src/main.cpp)
target_link_libraries(prism-studio PRIVATE
    prism_studio_objs
    Qt6::Core
    Qt6::Gui
    Qt6::Widgets
)
target_include_directories(prism-studio PRIVATE
    "${CMAKE_CURRENT_SOURCE_DIR}/src"
    "${PRISM_FFI_INCLUDE_DIR}"
)
target_compile_options(prism-studio PRIVATE
    -Wall -Wextra -Wpedantic -Wno-unused-parameter
)

if(PRISM_FFI_LIB)
    target_link_libraries(prism-studio PRIVATE "${PRISM_FFI_LIB}")
    set(_PRISM_BUILD_RPATH "$ORIGIN;${_PRISM_FOUND_DIR};${CMAKE_CURRENT_SOURCE_DIR}/../bin;/tmp/prismviz-target/release")
else()
    set(_PRISM_BUILD_RPATH "$ORIGIN;${CMAKE_CURRENT_SOURCE_DIR}/../bin;/tmp/prismviz-target/release")
    set_target_properties(prism-studio PROPERTIES EXCLUDE_FROM_ALL TRUE)
endif()

set_target_properties(prism-studio PROPERTIES
    BUILD_RPATH "${_PRISM_BUILD_RPATH}"
    INSTALL_RPATH "$ORIGIN;/tmp/prismviz-target/release"
    BUILD_RPATH_USE_ORIGIN TRUE
)

install(TARGETS prism-studio RUNTIME DESTINATION bin)
