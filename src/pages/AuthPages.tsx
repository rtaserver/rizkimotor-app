import { useState, type FormEvent, type ReactNode } from "react";
import { authApi, type AuthUser } from "../auth";
import { humanError } from "../errors";
import logo from "../assets/logo.png";

type Props = { onDone: (user: AuthUser) => void };

function AuthCard({
  title,
  subtitle,
  children,
}: {
  title: string;
  subtitle: string;
  children: ReactNode;
}) {
  return (
    <main className="auth-screen">
      <div className="auth-shell">
        <section className="auth-card">
          <div className="auth-card-brand">
            <img className="brand-logo" src={logo} alt="" />
            <div>
              <strong>RIZKI MOTOR</strong>
              <span>Bengkel Motor dan Spare Part</span>
            </div>
          </div>
          <div className="auth-card-head">
            <h1>{title}</h1>
            <p>{subtitle}</p>
          </div>
          {children}
        </section>
      </div>
    </main>
  );
}

export function SetupPage({ onDone }: Props) {
  const [name, setName] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    if (password !== confirm) {
      setError("Konfirmasi password tidak sama.");
      return;
    }
    setBusy(true);
    try {
      onDone(await authApi.setupOwner(name, username, password));
    } catch (err) {
      setError(humanError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <AuthCard
      title="Buat akun Owner"
      subtitle="Langkah pertama. Akun Owner dapat membuat akun Admin dan Pegawai."
    >
      <form className="stack" onSubmit={submit}>
        <label>
          Nama lengkap
          <input value={name} onChange={(e) => setName(e.target.value)} required autoFocus />
        </label>
        <label>
          Username
          <input value={username} onChange={(e) => setUsername(e.target.value)} required autoComplete="username" />
        </label>
        <div className="auth-grid">
          <label>
            Password
            <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required minLength={6} autoComplete="new-password" />
          </label>
          <label>
            Ulangi password
            <input type="password" value={confirm} onChange={(e) => setConfirm(e.target.value)} required minLength={6} autoComplete="new-password" />
          </label>
        </div>
        {error && <p className="error" role="alert">{error}</p>}
        <button type="submit" className="primary" disabled={busy}>
          {busy ? "Menyimpan..." : "Buat akun Owner"}
        </button>
      </form>
    </AuthCard>
  );
}

export function LoginPage({ onDone }: Props) {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [remember, setRemember] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      onDone(await authApi.login(username, password, remember));
    } catch (err) {
      setError(humanError(err));
      setPassword("");
    } finally {
      setBusy(false);
    }
  }

  return (
    <AuthCard title="Masuk ke kasir" subtitle="Gunakan akun yang diberikan Owner toko.">
      <form className="stack" onSubmit={submit}>
        <label>
          Username
          <input value={username} onChange={(e) => setUsername(e.target.value)} required autoFocus autoComplete="username" />
        </label>
        <label>
          Password
          <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required autoComplete="current-password" />
        </label>
        <label className="auth-check">
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
          />
          <span>Ingat saya di perangkat ini</span>
        </label>
        {error && <p className="error" role="alert">{error}</p>}
        <button type="submit" className="primary" disabled={busy}>
          {busy ? "Memeriksa..." : "Masuk"}
        </button>
      </form>
    </AuthCard>
  );
}