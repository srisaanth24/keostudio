# KEO Studio's translation program. LLAMA is the folder of llama.cpp 1.2.0 (github.com/ggml-org/llama.cpp).
cmake_minimum_required(VERSION 3.16)
project(keo-translate C CXX)
set(CMAKE_CXX_STANDARD 17)
set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
add_subdirectory(${LLAMA} llama EXCLUDE_FROM_ALL)
add_executable(keo-translate keo-translate.cpp)
target_link_libraries(keo-translate PRIVATE llama)
