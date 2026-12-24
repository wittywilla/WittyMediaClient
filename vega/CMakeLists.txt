# WittyMediaClient for Vega OS: the glue, the Rust library and FFmpeg in one package.
#
# build.sh runs this through the SDK's `vega build`, once for each architecture. It needs
#   WITTY_RUST_LIB  the Rust static library, which has vega_app_main()
#   WITTY_FFMPEG    the folder FFmpeg's shared libraries were installed to (with lib/ in it)
# given with -D, or by build.sh in inputs/<arch>.cmake.
#
# SPDX-License-Identifier: GPL-3.0-only
cmake_minimum_required(VERSION 3.22)
project(WittyMediaClient VERSION 0.10.0 LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

set(VEGA_PACKAGE_ID "com.wittywilla.wittymediaclient")

if(CMAKE_SYSTEM_PROCESSOR MATCHES "aarch64|arm64")
  set(WITTY_ARCH aarch64)
elseif(CMAKE_SYSTEM_PROCESSOR MATCHES "^arm")
  set(WITTY_ARCH armv7)
elseif(CMAKE_SYSTEM_PROCESSOR MATCHES "x86_64|amd64|AMD64")
  set(WITTY_ARCH x86_64)
else()
  message(FATAL_ERROR "No build for ${CMAKE_SYSTEM_PROCESSOR}: armv7, aarch64 and x86_64 only.")
endif()

if(NOT WITTY_RUST_LIB OR NOT WITTY_FFMPEG)
  include("${CMAKE_CURRENT_SOURCE_DIR}/inputs/${WITTY_ARCH}.cmake" OPTIONAL)
endif()
if(NOT WITTY_RUST_LIB OR NOT EXISTS "${WITTY_RUST_LIB}")
  message(FATAL_ERROR "WITTY_RUST_LIB has to name the Rust static library (now \"${WITTY_RUST_LIB}\"). Use build.sh.")
endif()
if(NOT WITTY_FFMPEG OR NOT IS_DIRECTORY "${WITTY_FFMPEG}/lib")
  message(FATAL_ERROR "WITTY_FFMPEG has to name the folder FFmpeg is in (now \"${WITTY_FFMPEG}\"). Use build.sh.")
endif()

find_package(Apmf REQUIRED)
find_package(Kepler REQUIRED)
include(vpt)

# The platform's interfaces the glue uses. The SDK makes their C++ headers from these.
kepler_add_idl_import_library(witty_idl
  PACKAGES
  com.amazon.kepler.a11y.settings
  com.amazon.kepler.application
  com.amazon.kepler.audio
  com.amazon.kepler.buffer
  com.amazon.kepler.graphics
  com.amazon.kepler.input.events
  com.amazon.kepler.media.control
  com.amazon.kepler.media.types
  com.amazon.kepler.media_descriptor
  com.amazon.kepler.messaging
  com.amazon.kepler.runtime
  com.amazon.kepler.tts
  com.amazon.kepler.vtrace
  com.amazon.kepler.w3cmedia
)

# FFmpeg's libraries, as real files with the names they ask for each other by (libavcodec.so.62), or without a number
# where they were built that way.
set(WITTY_FFMPEG_LIBS "")
foreach(name avformat avfilter avcodec swscale swresample avutil)
  file(GLOB found "${WITTY_FFMPEG}/lib/lib${name}.so.*")
  list(FILTER found INCLUDE REGEX "\\.so\\.[0-9]+$")
  if(NOT found AND EXISTS "${WITTY_FFMPEG}/lib/lib${name}.so")
    set(found "${WITTY_FFMPEG}/lib/lib${name}.so")
  endif()
  list(LENGTH found count)
  if(count GREATER 1)
    message(FATAL_ERROR "More than one lib${name} in ${WITTY_FFMPEG}/lib: ${found}")
  elseif(count EQUAL 1)
    get_filename_component(file "${found}" NAME)
    get_filename_component(real "${found}" REALPATH)
    configure_file("${real}" "${CMAKE_BINARY_DIR}/ffmpeg/${file}" COPYONLY)
    list(APPEND WITTY_FFMPEG_LIBS "${CMAKE_BINARY_DIR}/ffmpeg/${file}")
  elseif(name MATCHES "^(avformat|avcodec|avutil)$")
    message(FATAL_ERROR "There is no lib${name} in ${WITTY_FFMPEG}/lib.")
  endif()
endforeach()

kepler_add_library(witty SHARED
  glue/witty_vega.cpp
  glue/vegaplat/vegaplat.cpp
)
target_include_directories(witty PRIVATE glue glue/vegaplat)
target_compile_definitions(witty PRIVATE VEGA_PACKAGE_ID="${VEGA_PACKAGE_ID}")
target_compile_options(witty PRIVATE -O2 -Wall -Wextra)
# The Rust library calls the glue and the glue calls vega_app_main() in it: the glue comes first, as the start of it all.
target_link_libraries(witty PRIVATE
  "${WITTY_RUST_LIB}"
  ${WITTY_FFMPEG_LIBS}
  witty_idl
  pthread rt m ${CMAKE_DL_LIBS}
)
# A missing symbol is an error here and not on the television. The Rust library's own symbols stay inside.
target_link_options(witty PRIVATE "LINKER:--no-undefined" "LINKER:--gc-sections" "LINKER:--exclude-libs,ALL")

# The system looks for "/<package id>.entry_point_factory" in a library of that name.
set_target_properties(witty PROPERTIES PREFIX "" OUTPUT_NAME "${VEGA_PACKAGE_ID}.entry_point_factory")
kepler_install_components(witty IN_PROCESS "/${VEGA_PACKAGE_ID}.entry_point_factory")
install(FILES ${WITTY_FFMPEG_LIBS} DESTINATION lib)

# The icon, a splash.astc once there is one, and the licence of the code that is not ours.
set(PKGROOT "${CMAKE_BINARY_DIR}/pkgroot")
file(COPY "${CMAKE_CURRENT_SOURCE_DIR}/assets" DESTINATION "${PKGROOT}")
configure_file(glue/vegaplat/LICENSE "${PKGROOT}/assets/licenses/vegaplat.txt" COPYONLY)
vpt_add_assets(SEARCH_PATHS "${PKGROOT}")

vpt_add_library_target(witty)
vpt_add_manifest(SEARCH_PATHS "${CMAKE_CURRENT_SOURCE_DIR}")
vpt_create_package(NAME wittymediaclient)
