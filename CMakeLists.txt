cmake_minimum_required(VERSION 3.24)
project(LinoBrowserWin VERSION 1.7.7 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

option(LINO_USE_STUB_CEF "Build host syntax check against stub CEF headers (non-Windows CI/dev)" OFF)
option(LINO_PATCHED_CEF "Enable Track B patched CEF C++ kernel hook APIs (SetLinoSpaceConfig)" OFF)
set(CEF_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/third_party/cef" CACHE PATH "Path to CEF binary distribution")
set(LINO_CORE_LIB_DIR "${CMAKE_CURRENT_SOURCE_DIR}/target/release" CACHE PATH "Path to compiled lino_core static library")

set(HOST_SOURCES
    src/host/main.cc
    src/host/app/lino_cef_app.cc
    src/host/client/lino_cef_client.cc
    src/host/downloads/download_handler.cc
    src/host/media/media_controller.cc
    src/host/scripts/page_script_injector.cc
    src/host/window/win_frame_window.cc
    src/host/space/space_context_manager.cc
    src/host/tabs/tab_lifecycle_manager.cc
    src/host/extensions/chrome_extension_host.cc
    src/host/network/lino_resource_handler.cc
    src/host/agent/agent_page_bridge.cc
    src/host/bridge/js_host_binding.cc
    src/host/bridge/ui_scheme_handler.cc
)

if(WIN32 AND NOT LINO_USE_STUB_CEF)
    # Align CEF wrapper CRT (/MD) with Rust x86_64-pc-windows-msvc staticlibs (`lino_core.lib` / `lino_cable.lib`).
    set(USE_SANDBOX OFF CACHE BOOL "Disable CEF sandbox for direct WIN32 Lino.exe executable" FORCE)
    set(CEF_RUNTIME_LIBRARY_FLAG "/MD" CACHE STRING "Use dynamic MSVC CRT matching Rust staticlibs" FORCE)

    list(APPEND CMAKE_MODULE_PATH "${CEF_ROOT}/cmake")
    find_package(CEF REQUIRED)
    list(REMOVE_ITEM CEF_COMPILER_FLAGS "/WX")
    ADD_LOGICAL_TARGET("libcef_lib" "${CEF_LIB_DEBUG}" "${CEF_LIB_RELEASE}")
    add_subdirectory("${CEF_LIBCEF_DLL_WRAPPER_PATH}" libcef_dll_wrapper)

    add_executable(Lino WIN32 ${HOST_SOURCES} src/host/resources/lino.rc)
    add_dependencies(Lino libcef_dll_wrapper)
    target_include_directories(Lino PRIVATE
        ${CMAKE_CURRENT_SOURCE_DIR}/src/host
        ${CEF_ROOT}
    )
    message(STATUS "Lino CMake config: LINO_PATCHED_CEF=${LINO_PATCHED_CEF}")
    target_compile_definitions(Lino PRIVATE
        UNICODE _UNICODE WIN32_LEAN_AND_MEAN NOMINMAX
        LINO_CHROME_RUNTIME=1
    )
    if(LINO_PATCHED_CEF)
        target_compile_definitions(Lino PRIVATE LINO_PATCHED_CEF=1)
    endif()
    if(MSVC)
        target_compile_options(Lino PRIVATE /EHsc /W3 /MD)
    endif()

    find_library(LINO_CORE_LIB NAMES lino_core lino_core.lib PATHS "${LINO_CORE_LIB_DIR}" REQUIRED)
    find_library(LINO_CABLE_LIB NAMES lino_cable lino_cable.lib PATHS "${LINO_CORE_LIB_DIR}")

    target_link_libraries(Lino PRIVATE
        libcef_lib
        libcef_dll_wrapper
        ${CEF_STANDARD_LIBS}
        ${LINO_CORE_LIB}
        $<$<BOOL:${LINO_CABLE_LIB}>:${LINO_CABLE_LIB}>
        crypt32
        dwmapi
        uxtheme
        shlwapi
        ws2_32
        userenv
        bcrypt
        ntdll
        psapi
        advapi32
        iphlpapi
        secur32
        ncrypt
        schannel
        ole32
        oleaut32
        runtimeobject
        user32
        gdi32
        shell32
    )

    # Copy CEF runtime DLLs/resources, UI dist, sing-box.exe, lino-agent.exe, and AdBlock/WebScripts alongside Lino.exe
    add_custom_command(TARGET Lino POST_BUILD
        COMMAND ${CMAKE_COMMAND} -E copy_directory "${CEF_ROOT}/Release" "$<TARGET_FILE_DIR:Lino>"
        COMMAND ${CMAKE_COMMAND} -E copy_directory "${CEF_ROOT}/Resources" "$<TARGET_FILE_DIR:Lino>"
        COMMAND ${CMAKE_COMMAND} -E remove -f "$<TARGET_FILE_DIR:Lino>/libcef.lib" "$<TARGET_FILE_DIR:Lino>/cef_sandbox.lib"
        COMMAND ${CMAKE_COMMAND} -E copy_directory "${CMAKE_CURRENT_SOURCE_DIR}/resources" "$<TARGET_FILE_DIR:Lino>/resources"
        COMMAND ${CMAKE_COMMAND} -E copy_directory "${CMAKE_CURRENT_SOURCE_DIR}/ui/dist" "$<TARGET_FILE_DIR:Lino>/resources/ui"
        COMMENT "Staging CEF runtime, UI bundle, and Lino resources next to Lino.exe"
    )
else()
    # Cross-platform syntax verification target (macOS/Linux host checks)
    add_library(lino_host_syntax OBJECT ${HOST_SOURCES})
    target_include_directories(lino_host_syntax PRIVATE
        ${CMAKE_CURRENT_SOURCE_DIR}/src/host
        ${CMAKE_CURRENT_SOURCE_DIR}/src/host/stubs
    )
    target_compile_definitions(lino_host_syntax PRIVATE LINO_CEF_STUB=1 LINO_CHROME_RUNTIME=1)
endif()
