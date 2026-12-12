cmake_minimum_required(VERSION 3.22.1)
project("mikify_usb_audio")

add_library(mikify_usb_audio SHARED usb_audio.cpp)

find_library(log-lib log)

target_link_libraries(mikify_usb_audio ${log-lib})
