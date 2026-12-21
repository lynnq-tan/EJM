cmake_minimum_required(VERSION 3.16)
project(ejm-frontend VERSION 0.3.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_AUTOUIC ON)

find_package(Qt5 REQUIRED COMPONENTS Widgets Charts Network)

set(SOURCES
    src/main.cpp
    src/mainwindow.cpp
    src/loginwindow.cpp
    src/api_client.cpp
    src/dashboardwidget.cpp
    src/projetoswidget.cpp
    src/clienteswidget.cpp
    src/colaboradoreswidget.cpp
    src/prospeccaowidget.cpp
    src/inteligenciawidget.cpp
    src/contratoswidget.cpp
    src/financeiroswidget.cpp
    src/diretoriawidget.cpp
    src/perfilwidget.cpp
)

set(HEADERS
    src/mainwindow.h
    src/loginwindow.h
    src/api_client.h
    src/dashboardwidget.h
    src/projetoswidget.h
    src/clienteswidget.h
    src/colaboradoreswidget.h
    src/prospeccaowidget.h
    src/inteligenciawidget.h
    src/contratoswidget.h
    src/financeiroswidget.h
    src/diretoriawidget.h
    src/perfilwidget.h
    src/permissoes.h
)

set(RESOURCES
    resources/resources.qrc
)

if(WIN32)
    add_executable(${PROJECT_NAME} WIN32 ${SOURCES} ${HEADERS} ${RESOURCES})
else()
    add_executable(${PROJECT_NAME} ${SOURCES} ${HEADERS} ${RESOURCES})
endif()

target_link_libraries(${PROJECT_NAME} PRIVATE
    Qt5::Widgets
    Qt5::Charts
    Qt5::Network
)

target_include_directories(${PROJECT_NAME} PRIVATE src)

install(TARGETS ${PROJECT_NAME} DESTINATION bin)
