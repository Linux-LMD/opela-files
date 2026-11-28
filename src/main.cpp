#include "opela/ui/application.hpp"

int main(int argc, char* argv[]) {
  return opela::ui::run_application(argc, argv,
                                    {.id = QStringLiteral("opela-files"),
                                     .display_name = QStringLiteral("Fichiers"),
                                     .qml_module = QStringLiteral("Opela.Files")});
}
