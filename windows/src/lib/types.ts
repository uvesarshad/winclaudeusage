// FROZEN CONTRACT (wave 0): hand mirror of core/src/{state,model,settings,status,feed}.rs.
// Dates arrive as ISO-8601 strings. Change both sides together.

export type Iso = string;

export interface Limit {
  utilization: number;
  resetsAt: Iso | null;
}

export interface SessionCredits {
  used: number;
  limit: number;
  resetsAt: Iso | null;
}

export interface UsageData {
  session: Limit | null;
  weekly: Limit;
  weeklySonnet: Limit | null;
  weeklyFable: Limit | null;
  sessionCredits: SessionCredits | null;
}

export interface OverageData {
  spentMinor: number;
  limitMinor: number;
  currency: string;
  resetsAt: Iso | null;
}

export interface ResetGrant {
  title: string;
  count: number;
  expiresAt: Iso | null;
}

export interface UsageSnapshot {
  usage: UsageData;
  extra: OverageData | null;
  freeCreditsMinor: number;
  creditCurrency: string;
  limitResets: ResetGrant[];
  fetchedAt: Iso | null;
}

export type ResetTimeStyle = "countdown" | "date";
export type Appearance = "system" | "dark" | "light";

export interface Settings {
  usageAlerts: boolean;
  statusAlerts: boolean;
  shortcutEnabled: boolean;
  shortcut: string;
  paceMarker: boolean;
  resetTimeStyle: ResetTimeStyle;
  appearance: Appearance;
  trackedComponentIds: string[] | null;
  alertThresholds: number[];
  perLimitAlerts: boolean;
  feedUrl: string;
}

export interface SettingsPatch {
  usageAlerts?: boolean;
  statusAlerts?: boolean;
  shortcutEnabled?: boolean;
  shortcut?: string;
  paceMarker?: boolean;
  resetTimeStyle?: ResetTimeStyle;
  appearance?: Appearance;
  trackedComponentIds?: string[];
  alertThresholds?: number[];
  perLimitAlerts?: boolean;
  startWithWindows?: boolean;
}

export interface Incident {
  id: string;
  name: string;
  status: string;
  latestUpdate: string;
  updatedAt: Iso | null;
  componentIds: string[];
}

export interface Component {
  id: string;
  name: string;
  status: string;
}

export interface ComponentView extends Component {
  tracked: boolean;
}

export interface StatusView {
  effectiveIndicator: "none" | "minor" | "major" | "critical" | string;
  description: string;
  incidents: Incident[];
  affected: Component[];
  components: ComponentView[];
  hasIssue: boolean;
  lastUpdated: Iso | null;
}

export interface BannerButton {
  label: string;
  url: string | null;
  action: string | null;
  style: string | null;
}

export type BannerView =
  | { kind: "update"; version: string; title: string; body: string; buttons: BannerButton[] }
  | { kind: "message"; id: string; heading: string | null; title: string; body: string; buttons: BannerButton[] };

export type AuthStatus = "noCookie" | "ok" | "expired";

export interface CookieView {
  present: boolean;
  masked: string | null;
}

export interface FetchView {
  loading: boolean;
  error: string | null;
  info: string | null;
  lastSuccess: Iso | null;
  stale: boolean;
  consecutiveFailures: number;
}

export interface UpdateInstallView {
  canInstall: boolean;
  installing: boolean;
  progress: number | null;
  error: string | null;
}

export interface SystemView {
  autostart: boolean;
  hotkeyRegistered: boolean;
  hotkeyError: string | null;
  dark: boolean;
  highContrast: boolean;
  win11: boolean;
}

export type Section = "usage" | "status" | "settings" | "banner" | "cookie";

export interface UiView {
  showPinTip: boolean;
  openCookiePanel: boolean;
  focusSection: Section | null;
  focusSeq: number;
}

export interface HistoryPoint {
  at: Iso;
  session: number | null;
  weekly: number;
}

export interface AccountView {
  id: string;
  label: string;
  active: boolean;
}

export interface AppState {
  appVersion: string;
  cookie: CookieView;
  auth: AuthStatus;
  usage: UsageSnapshot | null;
  fetch: FetchView;
  status: StatusView | null;
  banner: BannerView | null;
  updateInstall: UpdateInstallView;
  settings: Settings;
  system: SystemView;
  ui: UiView;
  history: HistoryPoint[];
  accounts: AccountView[];
}
