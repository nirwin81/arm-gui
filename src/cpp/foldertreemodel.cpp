#include "foldertreemodel.h"

#include <QtCore/QCollator>
#include <QtCore/QDir>

#include <algorithm>

namespace {
#ifdef Q_OS_WIN
constexpr Qt::CaseSensitivity kCase = Qt::CaseInsensitive;
#else
constexpr Qt::CaseSensitivity kCase = Qt::CaseSensitive;
#endif

QString normalized(const QString& path)
{
    const QString p = path.trimmed();
    return p.isEmpty() ? QString() : QDir::cleanPath(QDir::fromNativeSeparators(p));
}

bool samePath(const QString& a, const QString& b)
{
    return a.compare(b, kCase) == 0;
}

// True if `path` is below folder `folder` (not equal to it).
bool isInside(const QString& path, const QString& folder)
{
    const QString prefix = folder.endsWith(u'/') ? folder : folder + u'/';
    return path.size() > prefix.size() && path.startsWith(prefix, kCase);
}
}

FolderTreeModel::FolderTreeModel(QObject* parent)
    : QFileSystemModel(parent)
{
    setFilter(QDir::AllDirs | QDir::NoDotAndDotDot | QDir::Drives);
    setReadOnly(true);
    setRootPath(QString());
}

void FolderTreeModel::setCheckedPaths(const QStringList& paths)
{
    commit(paths);
}

QModelIndex FolderTreeModel::indexForPath(const QString& path) const
{
    const QString p = normalized(path);
    if (p.isEmpty() || QDir::isRelativePath(p))
        return {};
    return index(p);
}

Qt::CheckState FolderTreeModel::stateFor(const QString& path) const
{
    bool below = false;
    for (const QString& c : m_checked) {
        if (samePath(c, path) || isInside(path, c))
            return Qt::Checked;
        below = below || isInside(c, path);
    }
    return below ? Qt::PartiallyChecked : Qt::Unchecked;
}

QStringList FolderTreeModel::subfolders(const QString& path) const
{
    QDir dir(path);
    QStringList out;
    for (const QString& name : dir.entryList(filter() & ~QDir::Drives, QDir::Name))
        out << normalized(dir.filePath(name));
    return out;
}

void FolderTreeModel::toggle(const QModelIndex& index)
{
    if (!index.isValid())
        return;
    const QString path = normalized(filePath(index));
    QStringList next = m_checked;

    if (stateFor(path) != Qt::Checked) {
        // Tick it; folders ticked below it are now covered by it.
        next.removeIf([&](const QString& c) { return isInside(c, path); });
        next << path;
        commit(next);
        return;
    }

    const auto self = std::find_if(next.begin(), next.end(), [&](const QString& c) { return samePath(c, path); });
    if (self != next.end()) {
        next.erase(self);
        commit(next);
        return;
    }

    // Ticked because an ancestor is: swap that ancestor for its subfolders,
    // level by level down to this one, leaving this one out.
    const auto ancestor = std::find_if(next.begin(), next.end(), [&](const QString& c) { return isInside(path, c); });
    QString cur = *ancestor;
    next.erase(ancestor);
    while (!samePath(cur, path)) {
        QString step;
        for (const QString& sub : subfolders(cur)) {
            if (samePath(sub, path) || isInside(path, sub))
                step = sub;
            else
                next << sub;
        }
        if (step.isEmpty())
            break; // the folder has gone from the disk
        cur = step;
    }
    commit(next);
}

void FolderTreeModel::commit(QStringList paths)
{
    for (QString& p : paths)
        p = normalized(p);
    paths.removeIf([](const QString& p) { return p.isEmpty(); });

    QStringList kept;
    for (const QString& p : std::as_const(paths)) {
        const bool covered = std::any_of(paths.cbegin(), paths.cend(), [&](const QString& o) { return isInside(p, o); });
        const bool dup = std::any_of(kept.cbegin(), kept.cend(), [&](const QString& o) { return samePath(p, o); });
        if (!covered && !dup)
            kept << p;
    }
    QCollator collator;
    collator.setNumericMode(true);
    collator.setCaseSensitivity(Qt::CaseInsensitive);
    std::sort(kept.begin(), kept.end(), collator);

    if (kept == m_checked)
        return;
    m_checked = kept;
    emit checkedPathsChanged();
    refresh(QModelIndex());
}

// Tell the view every loaded folder's tick may have changed.
void FolderTreeModel::refresh(const QModelIndex& parent)
{
    const int rows = rowCount(parent);
    if (rows == 0)
        return;
    emit dataChanged(index(0, 0, parent), index(rows - 1, 0, parent), { Qt::CheckStateRole });
    for (int r = 0; r < rows; ++r)
        refresh(index(r, 0, parent));
}

int FolderTreeModel::columnCount(const QModelIndex& parent) const
{
    return parent.column() > 0 ? 0 : 1;
}

QVariant FolderTreeModel::data(const QModelIndex& index, int role) const
{
    if (role == Qt::CheckStateRole && index.isValid() && index.column() == 0)
        return static_cast<int>(stateFor(normalized(filePath(index))));
    return QFileSystemModel::data(index, role);
}

QHash<int, QByteArray> FolderTreeModel::roleNames() const
{
    auto names = QFileSystemModel::roleNames();
    names.insert(Qt::CheckStateRole, QByteArrayLiteral("checkState"));
    return names;
}
