import { useCallback, useEffect, useState } from "react";
import { authApi, ROLE_LABEL, type AuthUser, type Role } from "../auth";
import { IconEdit, IconPlus, IconUsers } from "../icons";
import { ConfirmDialog, ErrorState, Modal, useToast } from "../ui";
import { humanError } from "../errors";

export default function UsersPage({
  currentUserId,
  onUserChange,
}: {
  currentUserId: number;
  onUserChange: (user: AuthUser) => void;
}) {
  const toast = useToast();
  const [users, setUsers] = useState<AuthUser[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<AuthUser | null>(null);
  const [confirmBusy, setConfirmBusy] = useState(false);
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState<AuthUser | null>(null);
  const [name, setName] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [role, setRole] = useState<Role>("pegawai");
  const [saving, setSaving] = useState(false);

  const load = useCallback(() => {
  setLoadError(null);
    setLoading(true);
    authApi
      .listUsers()
      .then(setUsers)
      .catch((err) => {
        const message = humanError(err);
        setLoadError(message);
      })
      .finally(() => setLoading(false));
  }, [toast]);

  useEffect(() => {
    load();
  }, [load]);

  const openCreate = () => {
    setEditing(null);
    setName("");
    setUsername("");
    setPassword("");
    setRole("pegawai");
    setOpen(true);
  };

  const openEdit = (user: AuthUser) => {
    setEditing(user);
    setName(user.name);
    setUsername(user.username);
    setPassword("");
    setRole(user.role);
    setOpen(true);
  };

  const submit = async () => {
    const cleanName = name.trim();
    const cleanUsername = username.trim();
    if (!cleanName) return toast("error", "Nama wajib diisi.");
    if (!cleanUsername) return toast("error", "Username wajib diisi.");
    if (!editing && password.length < 6) return toast("error", "Password minimal 6 karakter.");
    if (editing && password && password.length < 6) return toast("error", "Password minimal 6 karakter.");
    setSaving(true);
    try {
      if (editing) {
        const updated = await authApi.updateUser(editing.id, {
          name: cleanName,
          username: cleanUsername,
          role,
          password,
        });
        // Owner yang mengubah akunnya sendiri perlu melihat data barunya
        // langsung di sesi ini, bukan setelah login ulang.
        if (editing.id === currentUserId) onUserChange(updated);
        toast("success", "Akun diperbarui.");
      } else {
        await authApi.createUser({
          name: cleanName,
          username: cleanUsername,
          password,
          role: role === "owner" ? "admin" : role,
        });
        toast("success", "Akun dibuat.");
      }
      setOpen(false);
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setSaving(false);
    }
  };

  const toggle = async () => {
    if (!confirming) return;
    setConfirmBusy(true);
    try {
      await authApi.setUserActive(confirming.id, !confirming.active);
      toast("success", confirming.active ? "Akun dinonaktifkan." : "Akun diaktifkan.");
      setConfirming(null);
      load();
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setConfirmBusy(false);
    }
  };

  return (
    <div className="page">
      <header className="page-head">
        <div>
          <h1>Pengguna</h1>
          <p>Kelola akun owner, admin, dan pegawai.</p>
        </div>
        <div className="page-actions">
          <button type="button" className="btn btn-primary" onClick={openCreate}>
            <IconPlus size={15} /> Tambah Akun
          </button>
        </div>
      </header>

      <section className="card">
        {loading ? (
          <div className="loading-row"><span className="spinner" /> Memuat akun...</div>
        ) : loadError ? (
          <ErrorState title="Akun gagal dimuat" description={loadError} onRetry={load} />
        ) : users.length === 0 ? (
          <div className="empty-state">
            <div className="empty-icon"><IconUsers size={30} /></div>
            <p className="empty-title">Belum ada akun</p>
          </div>
        ) : (
          <div className="table-wrap">
            <table className="data-table responsive-table">
              <thead>
                <tr>
                  <th>Nama</th>
                  <th>Username</th>
                  <th>Role</th>
                  <th>Status</th>
                  <th className="actions">Aksi</th>
                </tr>
              </thead>
              <tbody>
                {users.map((user) => (
                  <tr key={user.id}>
                    <td className="cell-primary">
                      <div className="product-name-cell">
                        <div className="avatar">
                  {user.avatar ? <img src={user.avatar} alt="" /> : user.name.slice(0, 1).toUpperCase()}
                </div>
                        <div>
                          <p className="name">{user.name}</p>
                          {user.id === currentUserId ? <p className="sub">Akun Anda</p> : null}
                        </div>
                      </div>
                    </td>
                    <td data-label="Username">{user.username}</td>
                    <td data-label="Role">
                      <span className={`badge ${user.role === "owner" ? "badge-brand" : user.role === "admin" ? "badge-warning" : "badge-neutral"}`}>
                        {ROLE_LABEL[user.role]}
                      </span>
                    </td>
                    <td data-label="Status">
                      {user.active ? <span className="badge badge-success">Aktif</span> : <span className="badge badge-danger">Nonaktif</span>}
                    </td>
                    <td className="actions">
                      <div className="row-actions">
                        <button type="button" className="btn btn-ghost btn-icon btn-sm" onClick={() => openEdit(user)} title="Edit" aria-label="Edit">
                          <IconEdit size={14} />
                        </button>
                        {user.id !== currentUserId ? (
                          <button type="button" className="btn btn-secondary btn-sm" onClick={() => setConfirming(user)}>
                            {user.active ? "Nonaktifkan" : "Aktifkan"}
                          </button>
                        ) : null}
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>

      <Modal
        open={open}
        title={editing ? "Edit Akun" : "Tambah Akun"}
        subtitle={editing ? `@${editing.username}` : "Buat akun untuk admin atau pegawai."}
        onClose={() => setOpen(false)}
      >
        <div className="stack">
          <label className="field">
            <span>Nama lengkap</span>
            <input className="input" value={name} onChange={(event) => setName(event.target.value)} autoFocus />
          </label>
          <label className="field">
            <span>Username</span>
            <input className="input mono" value={username} onChange={(event) => setUsername(event.target.value)} autoComplete="off" />
          </label>
          <label className="field">
            <span>{editing ? "Password baru (opsional)" : "Password"}</span>
            <input
              className="input"
              type="password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              autoComplete="new-password"
              placeholder={editing ? "Kosongkan bila tidak diubah" : "Minimal 6 karakter"}
            />
          </label>
          <label className="field">
            <span>Role</span>
            <select className="select" value={role} onChange={(event) => setRole(event.target.value as Role)}>
              <option value="pegawai">Pegawai</option>
              <option value="admin">Admin</option>
              {editing?.role === "owner" ? <option value="owner">Owner</option> : null}
            </select>
          </label>
          <div className="form-actions">
            <button type="button" className="btn btn-secondary" onClick={() => setOpen(false)}>Batal</button>
            <button type="button" className="btn btn-primary" onClick={submit} disabled={saving}>
              {saving ? "Menyimpan..." : "Simpan"}
            </button>
          </div>
        </div>
      </Modal>

      <ConfirmDialog
        open={confirming !== null}
        title={confirming?.active ? "Nonaktifkan akun?" : "Aktifkan akun?"}
        description={confirming ? confirming.active
          ? `${confirming.name} tidak akan bisa masuk sampai akun diaktifkan lagi.`
          : `${confirming.name} akan bisa masuk kembali dengan password yang sama.` : ""}
        confirmLabel={confirming?.active ? "Nonaktifkan" : "Aktifkan"}
        tone={confirming?.active ? "danger" : "primary"}
        busy={confirmBusy}
        onConfirm={toggle}
        onClose={() => {
          if (!confirmBusy) setConfirming(null);
        }}
      />
    </div>
  );
}