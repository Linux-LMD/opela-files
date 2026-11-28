opela_add_app(files
  URI Opela.Files
  QML_FILES
    qml/Main.qml
    qml/FileRow.qml
    qml/NamePrompt.qml
  SOURCES
    src/directory_model.cpp
    src/directory_model.hpp
  DEPENDENCIES
    QtQml.Models
  LIBRARIES
    Qt6::Gui)
