#include "directory_model.hpp"

#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QLocale>
#include <QStandardPaths>
#include <QUrl>

namespace opela::files {

namespace {
QString trash_directory() {
  return QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) +
         QStringLiteral("/Trash/files");
}

QString standard_directory(QStandardPaths::StandardLocation location) {
  const QString directory = QStandardPaths::writableLocation(location);
  return directory.isEmpty() ? QDir::homePath() : directory;
}
}  // namespace

DirectoryModel::DirectoryModel(QObject* parent) : QAbstractListModel{parent} {
  connect(&watcher_, &QFileSystemWatcher::directoryChanged, this, &DirectoryModel::refresh);
}

int DirectoryModel::rowCount(const QModelIndex& parent) const {
  return parent.isValid() ? 0 : count();
}

QVariant DirectoryModel::data(const QModelIndex& index, int role) const {
  if (!checkIndex(index, CheckIndexOption::IndexIsValid)) return {};
  const QFileInfo& entry = entries_.at(index.row());
  switch (role) {
    case NameRole:
      return entry.fileName();
    case PathRole:
      return entry.absoluteFilePath();
    case IsDirRole:
      return entry.isDir();
    case SizeRole:
      return entry.isDir() ? QString{} : QLocale{}.formattedDataSize(entry.size());
    case ModifiedRole:
      return QLocale{}.toString(entry.lastModified(), QLocale::ShortFormat);
    default:
      return {};
  }
}

QHash<int, QByteArray> DirectoryModel::roleNames() const {
  return {{NameRole, "name"},
          {PathRole, "filePath"},
          {IsDirRole, "isDir"},
          {SizeRole, "size"},
          {ModifiedRole, "modified"}};
}

void DirectoryModel::setShowHidden(bool show) {
  if (show == show_hidden_) return;
  show_hidden_ = show;
  emit showHiddenChanged();
  refresh();
}

bool DirectoryModel::canGoUp() const { return !path_.isEmpty() && !QDir{path_}.isRoot(); }

bool DirectoryModel::inTrash() const {
  const QString trash = trash_directory();
  return path_ == trash || path_.startsWith(trash + u'/');
}

void DirectoryModel::openPlace(const QString& place) {
  if (place == QStringLiteral("home")) {
    enter(QDir::homePath());
  } else if (place == QStringLiteral("documents")) {
    enter(standard_directory(QStandardPaths::DocumentsLocation));
  } else if (place == QStringLiteral("downloads")) {
    enter(standard_directory(QStandardPaths::DownloadLocation));
  } else if (place == QStringLiteral("trash")) {
    QDir{}.mkpath(trash_directory());
    enter(trash_directory());
  } else {
    enter(place);
  }
}

void DirectoryModel::goUp() {
  if (!canGoUp()) return;
  QDir directory{path_};
  if (directory.cdUp()) enter(directory.absolutePath());
}

void DirectoryModel::open(const QString& file_path) {
  if (QFileInfo{file_path}.isDir()) {
    enter(file_path);
  } else if (!QDesktopServices::openUrl(QUrl::fromLocalFile(file_path))) {
    fail(QStringLiteral("Aucune application ne peut ouvrir ce fichier."));
  }
}

bool DirectoryModel::createFolder(const QString& name) {
  if (!valid_name(name)) return false;
  if (!QDir{path_}.mkdir(name)) {
    return fail(QStringLiteral("Impossible de créer « %1 ».").arg(name));
  }
  refresh();
  return true;
}

bool DirectoryModel::rename(const QString& file_path, const QString& name) {
  if (!valid_name(name)) return false;
  const QFileInfo source{file_path};
  const QString target = source.absoluteDir().filePath(name);
  if (target == source.absoluteFilePath()) return true;
  // Ne jamais écraser un élément existant (lien cassé compris).
  if (const QFileInfo existing{target}; existing.exists() || existing.isSymLink()) {
    return fail(QStringLiteral("« %1 » existe déjà.").arg(name));
  }
  if (!QDir{}.rename(source.absoluteFilePath(), target)) {
    return fail(QStringLiteral("Impossible de renommer « %1 ».").arg(source.fileName()));
  }
  refresh();
  return true;
}

bool DirectoryModel::moveToTrash(const QStringList& file_paths) {
  if (inTrash()) return fail(QStringLiteral("Ces éléments sont déjà dans la corbeille."));
  QStringList failed;
  for (const QString& file_path : file_paths) {
    if (!QFile::moveToTrash(file_path)) failed << QFileInfo{file_path}.fileName();
  }
  refresh();
  if (failed.isEmpty()) return true;
  return fail(QStringLiteral("Non mis à la corbeille : %1").arg(failed.join(QStringLiteral(", "))));
}

void DirectoryModel::enter(const QString& directory) {
  const QFileInfo info{directory};
  if (!info.isDir() || !info.isReadable() || !info.isExecutable()) {
    fail(QStringLiteral("Dossier inaccessible : %1").arg(directory));
    return;
  }
  const QString absolute = QDir::cleanPath(info.absoluteFilePath());
  if (!watcher_.directories().isEmpty()) watcher_.removePaths(watcher_.directories());
  path_ = absolute;
  watcher_.addPath(path_);
  if (!error_.isEmpty()) {
    error_.clear();
    emit errorChanged();
  }
  refresh();
  emit pathChanged();
}

void DirectoryModel::refresh() {
  if (path_.isEmpty()) return;
  QDir::Filters filters = QDir::AllEntries | QDir::NoDotAndDotDot | QDir::System;
  if (show_hidden_) filters |= QDir::Hidden;
  beginResetModel();
  entries_ = QDir{path_}.entryInfoList(filters, QDir::DirsFirst | QDir::Name | QDir::IgnoreCase |
                                                    QDir::LocaleAware);
  endResetModel();
  emit countChanged();
}

bool DirectoryModel::fail(const QString& message) {
  error_ = message;
  emit errorChanged();
  return false;
}

bool DirectoryModel::valid_name(const QString& name) {
  if (name.isEmpty() || name == QStringLiteral(".") || name == QStringLiteral("..") ||
      name.contains(u'/')) {
    return fail(QStringLiteral("Nom invalide."));
  }
  if (!error_.isEmpty()) {
    error_.clear();
    emit errorChanged();
  }
  return true;
}

}  // namespace opela::files
