#pragma once

#include <QAbstractListModel>
#include <QFileInfoList>
#include <QFileSystemWatcher>
#include <QString>
#include <QStringList>
#include <QtQml/qqmlregistration.h>

namespace opela::files {

// Contenu d'un dossier (dossiers d'abord), actualisé quand il change sur le disque.
// Aucune opération ne supprime définitivement : on ne fait que mettre à la corbeille.
class DirectoryModel : public QAbstractListModel {
  Q_OBJECT
  QML_ELEMENT
  Q_PROPERTY(QString path READ path NOTIFY pathChanged)
  Q_PROPERTY(bool showHidden READ showHidden WRITE setShowHidden NOTIFY showHiddenChanged)
  Q_PROPERTY(bool canGoUp READ canGoUp NOTIFY pathChanged)
  Q_PROPERTY(bool inTrash READ inTrash NOTIFY pathChanged)
  Q_PROPERTY(int count READ count NOTIFY countChanged)
  Q_PROPERTY(QString error READ error NOTIFY errorChanged)  // vide si tout va bien

 public:
  enum Role { NameRole = Qt::UserRole + 1, PathRole, IsDirRole, SizeRole, ModifiedRole };

  explicit DirectoryModel(QObject* parent = nullptr);

  [[nodiscard]] int rowCount(const QModelIndex& parent = {}) const override;
  [[nodiscard]] QVariant data(const QModelIndex& index, int role) const override;
  [[nodiscard]] QHash<int, QByteArray> roleNames() const override;

  [[nodiscard]] QString path() const { return path_; }
  [[nodiscard]] bool showHidden() const noexcept { return show_hidden_; }
  void setShowHidden(bool show);
  [[nodiscard]] bool canGoUp() const;
  [[nodiscard]] bool inTrash() const;
  [[nodiscard]] int count() const { return static_cast<int>(entries_.size()); }
  [[nodiscard]] QString error() const { return error_; }

  // « home », « documents », « downloads » ou « trash » ; tout autre texte est un chemin.
  Q_INVOKABLE void openPlace(const QString& place);
  Q_INVOKABLE void goUp();
  Q_INVOKABLE void open(const QString& file_path);  // entre dans un dossier, ouvre un fichier
  Q_INVOKABLE bool createFolder(const QString& name);
  Q_INVOKABLE bool rename(const QString& file_path, const QString& name);
  Q_INVOKABLE bool moveToTrash(const QStringList& file_paths);

 signals:
  void pathChanged();
  void showHiddenChanged();
  void countChanged();
  void errorChanged();

 private:
  void enter(const QString& directory);
  void refresh();
  bool fail(const QString& message);
  [[nodiscard]] bool valid_name(const QString& name);

  QString path_;
  QFileInfoList entries_;
  QFileSystemWatcher watcher_;
  QString error_;
  bool show_hidden_{false};
};

}  // namespace opela::files
