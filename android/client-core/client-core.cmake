# Build the port from source, even when using upstream's unchanged libtgrust.a.
# Upstream's prelinked Rust symbols are private to that archive.
set(_core "${CMAKE_CURRENT_LIST_DIR}")
if(ANDROID_ABI STREQUAL "arm64-v8a")
    set(_triple aarch64-linux-android)
elseif(ANDROID_ABI STREQUAL "armeabi-v7a")
    set(_triple armv7-linux-androideabi)
elseif(ANDROID_ABI STREQUAL "x86")
    set(_triple i686-linux-android)
elseif(ANDROID_ABI STREQUAL "x86_64")
    set(_triple x86_64-linux-android)
else()
    message(FATAL_ERROR "Unsupported Rust client ABI ${ANDROID_ABI}")
endif()
find_program(CLIENT_CARGO cargo HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)
set(_target "${CMAKE_CURRENT_BINARY_DIR}/client-cargo")
set(_archive "${_target}/${_triple}/release/libtelegram_client_core.a")
file(GLOB_RECURSE _core_sources CONFIGURE_DEPENDS "${_core}/src/*.rs")
add_custom_command(OUTPUT "${_archive}"
    COMMAND "${CLIENT_CARGO}" build --lib --release --frozen --target "${_triple}"
        --manifest-path "${_core}/Cargo.toml" --target-dir "${_target}"
    DEPENDS ${_core_sources} "${_core}/Cargo.toml" "${_core}/Cargo.lock"
    WORKING_DIRECTORY "${_core}" VERBATIM)
add_custom_target(client_core_build DEPENDS "${_archive}")
add_library(client_core STATIC IMPORTED)
set_target_properties(client_core PROPERTIES IMPORTED_LOCATION "${_archive}")
add_dependencies(client_core client_core_build)
