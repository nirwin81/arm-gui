#pragma once

#include <QtCore/QStringList>
#include <QtGui/QFileSystemModel>
#include <QtQml/qqmlregistration.h>

// The folders on this computer, for a QML TreeView with a tickbox on each.
//
// `checkedPaths` holds the ticked folders. Each is searched recursively, so
// a folder below a ticked one shows as ticked too, and a folder with ticked
// folders somewhere below it shows as partly ticked. Unticking a folder that
// is only ticked because of an ancestor replaces that ancestor with its
// other subfolders, so the rest of it stays chosen. `checkedPaths` never
// holds a folder together with one inside it.
class FolderTreeModel : public QFileSystemModel
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QStringList checkedPaths READ checkedPaths WRITE setCheckedPaths NOTIFY checkedPathsChanged)

public:
    explicit FolderTreeModel(QObject* parent = nullptr);

    QStringList checkedPaths() const { return m_checked; }
    void setCheckedPaths(const QStringList& paths);

    // Tick the folder if it is unticked or partly ticked, else untick it.
    Q_INVOKABLE void toggle(const QModelIndex& index);
    // The index of a folder (empty if the path is blank or not absolute).
    Q_INVOKABLE QModelIndex indexForPath(const QString& path) const;

    int columnCount(const QModelIndex& parent = QModelIndex()) const override;
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override;
    QHash<int, QByteArray> roleNames() const override;

signals:
    void checkedPathsChanged();

private:
    Qt::CheckState stateFor(const QString& path) const;
    QStringList subfolders(const QString& path) const;
    void commit(QStringList paths);
    void refresh(const QModelIndex& parent);

    QStringList m_checked;
};
