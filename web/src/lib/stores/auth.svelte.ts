import {
  demoLogin as apiDemoLogin,
  demoSwitch as apiDemoSwitch,
  getMe,
  login as apiLogin,
  logout as apiLogout,
  type AuthSession,
  type LoginPayload,
  type UserRole,
} from "../api/auth";
import { setUnauthorizedHandler } from "../api/client";
import {
  register as apiRegister,
  type RegisterPayload,
} from "../api/signup";

class AuthStore {
  session = $state<AuthSession | null>(null);
  initialized = $state(false);
  loading = $state(false);

  private pendingInit: Promise<AuthSession | null> | null = null;

  constructor() {
    setUnauthorizedHandler(() => {
      this.session = null;
      this.initialized = true;
    });
  }

  get isAuthenticated(): boolean {
    return this.session !== null;
  }

  async init(): Promise<AuthSession | null> {
    if (this.initialized) return this.session;
    if (this.pendingInit) return this.pendingInit;

    this.loading = true;
    this.pendingInit = (async () => {
      try {
        const me = await getMe();
        this.session = me;
        return me;
      } catch {
        this.session = null;
        return null;
      } finally {
        this.initialized = true;
        this.loading = false;
        this.pendingInit = null;
      }
    })();

    return this.pendingInit;
  }

  async signUp(payload: RegisterPayload): Promise<void> {
    this.loading = true;
    try {
      await apiRegister(payload);
      try {
        await apiLogout();
      } catch {
        // Sesi lokal tetap dibersihkan agar pengguna masuk ulang di /masuk.
      }
      this.session = null;
      this.initialized = true;
    } finally {
      this.loading = false;
    }
  }

  async signIn(payload: LoginPayload): Promise<AuthSession> {
    this.loading = true;
    try {
      const nextSession = await apiLogin(payload);
      this.session = nextSession;
      this.initialized = true;
      return nextSession;
    } finally {
      this.loading = false;
    }
  }

  async signOut(): Promise<void> {
    this.loading = true;
    try {
      await apiLogout();
    } finally {
      this.session = null;
      this.initialized = true;
      this.loading = false;
    }
  }

  async signInDemo(): Promise<AuthSession> {
    // Tunggu pemeriksaan sesi awal agar hasilnya tidak menimpa sesi demo.
    await this.init();
    const nextSession = await apiDemoLogin();
    this.session = nextSession;
    return nextSession;
  }

  async switchDemoRole(role: UserRole): Promise<AuthSession> {
    const nextSession = await apiDemoSwitch(role);
    this.session = nextSession;
    this.initialized = true;
    return nextSession;
  }

  clear(): void {
    this.session = null;
  }
}

export const authStore = new AuthStore();
