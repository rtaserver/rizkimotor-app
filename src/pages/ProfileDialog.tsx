import { useEffect, useRef, useState, type FormEvent } from "react";
import { authApi, ROLE_LABEL, type AuthUser } from "../auth";
import { humanError } from "../errors";
import { readCompressedImage } from "../image";
import { Modal, useToast } from "../ui";

type Props = {
  open: boolean;
  user: AuthUser;
  onClose: () => void;
  onSaved: (user: AuthUser) => void;
};

const initialsOf = (name: string) =>
  name
    .split(" ")
    .map((part) => part[0])
    .slice(0, 2)
    .join("")
    .toUpperCase();

export default function ProfileDialog({ open, user, onClose, onSaved }: Props) {
  const [busy, setBusy] = useState(false);
  const [oldPassword, setOldPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [passwordBusy, setPasswordBusy] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const toast = useToast();

  useEffect(() => {
    if (open) return;
    setOldPassword("");
    setNewPassword("");
    setConfirmPassword("");
  }, [open]);

  async function apply(avatar: string | null) {
    setBusy(true);
    try {
      onSaved(await authApi.updateMyAvatar(avatar));
      toast("success", avatar ? "Foto profil diperbarui." : "Foto profil dihapus.");
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setBusy(false);
      if (inputRef.current) inputRef.current.value = "";
    }
  }

  async function changePassword(event: FormEvent) {
    event.preventDefault();
    if (passwordBusy) return;
    if (!oldPassword) return toast("error", "Password saat ini wajib diisi.");
    if (newPassword.length < 6) return toast("error", "Password baru minimal 6 karakter.");
    if (newPassword !== confirmPassword) return toast("error", "Konfirmasi password tidak sama.");
    setPasswordBusy(true);
    try {
      await authApi.changeMyPassword(oldPassword, newPassword);
      toast("success", "Password berhasil diubah.");
      setOldPassword("");
      setNewPassword("");
      setConfirmPassword("");
    } catch (err) {
      toast("error", humanError(err));
    } finally {
      setPasswordBusy(false);
    }
  }

  async function pick(file: File | undefined) {
    if (!file) return;
    setBusy(true);
    try {
      const data = await readCompressedImage(file);
      setBusy(false);
      await apply(data);
    } catch (err) {
      setBusy(false);
      toast("error", humanError(err));
      if (inputRef.current) inputRef.current.value = "";
    }
  }

  return (
    <Modal
      open={open}
      title="Profil saya"
      subtitle={`${ROLE_LABEL[user.role]} · @${user.username}`}
      onClose={onClose}
    >
      <div className="profile-head">
        <div className="profile-photo">
          {user.avatar ? (
            <img src={user.avatar} alt={`Foto profil ${user.name}`} />
          ) : (
            <span aria-hidden="true">{initialsOf(user.name) || "RM"}</span>
          )}
        </div>
        <div className="profile-copy">
          <strong>{user.name}</strong>
          <span>Foto ini tampil di menu samping dan daftar pengguna.</span>
        </div>
      </div>

      <div className="profile-actions">
        <label className={`btn btn-primary file-pick${busy ? " is-busy" : ""}`}>
          {busy ? "Menyimpan..." : user.avatar ? "Ganti foto" : "Unggah foto"}
          <input
            ref={inputRef}
            type="file"
            accept="image/*"
            aria-label="Pilih foto profil"
            disabled={busy}
            onChange={(event) => void pick(event.target.files?.[0])}
          />
        </label>
        {user.avatar ? (
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={() => void apply(null)}
          >
            Hapus foto
          </button>
        ) : null}
      </div>
      <p className="profile-hint">JPG atau PNG, maksimal 12 MB. Foto diperkecil otomatis agar aplikasi tetap ringan.</p>

      <form className="profile-password" onSubmit={changePassword}>
        <h3 className="section-title">Ubah Password</h3>
        <div className="stack">
          <label className="field">
            <span>Password saat ini</span>
            <input
              className="input"
              type="password"
              value={oldPassword}
              onChange={(event) => setOldPassword(event.target.value)}
              autoComplete="current-password"
            />
          </label>
          <div className="form-grid">
            <label className="field">
              <span>Password baru</span>
              <input
                className="input"
                type="password"
                value={newPassword}
                onChange={(event) => setNewPassword(event.target.value)}
                autoComplete="new-password"
                placeholder="Minimal 6 karakter"
              />
            </label>
            <label className="field">
              <span>Ulangi password baru</span>
              <input
                className="input"
                type="password"
                value={confirmPassword}
                onChange={(event) => setConfirmPassword(event.target.value)}
                autoComplete="new-password"
              />
            </label>
          </div>
          <div className="form-actions">
            <button type="submit" className="btn btn-secondary" disabled={passwordBusy}>
              {passwordBusy ? "Menyimpan..." : "Ubah Password"}
            </button>
          </div>
        </div>
      </form>
    </Modal>
  );
}
