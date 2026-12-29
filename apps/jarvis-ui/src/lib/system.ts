import { json, request } from './api'

/** Something JARVIS did, or was asked to do, on this computer. */
export interface ToolRun {
  id: string
  tool: string
  summary: string
  risk: 'read_only' | 'reversible' | 'destructive'
  origin: 'model' | 'user'
  message_id: string | null
  status:
    | 'pending'
    | 'running'
    | 'done'
    | 'failed'
    | 'denied'
    | 'expired'
    | 'cancelled'
  error: string | null
  created_at: number
  /** What exactly it would affect. Only while it is pending. */
  detail?: string
}

export interface RunList {
  access: 'off' | 'read-only' | 'full'
  runs: ToolRun[]
}

export interface Hardware {
  cpu: {
    name: string
    threads: number
    usage_percent: number | null
    temperature_c: number | null
  }
  memory: {
    used_bytes: number
    total_bytes: number
    swap_used_bytes: number
    swap_total_bytes: number
  }
  gpus: {
    name: string
    asleep: boolean
    usage_percent: number | null
    memory_used_bytes: number | null
    memory_total_bytes: number | null
    temperature_c: number | null
    power_watts: number | null
  }[]
  disks: { mount: string; used_bytes: number; total_bytes: number }[]
  battery: {
    percent: number
    state: string
    minutes_left: number | null
  } | null
}

export interface InstalledApp {
  id: string
  name: string
  description: string | null
  windows: string[]
}

export interface Desktop {
  monitors: {
    name: string
    description: string
    width: number
    height: number
    refresh_hz: number
    workspace: string
    focused: boolean
  }[]
  workspaces: {
    name: string
    monitor: string
    windows: number
    active: boolean
  }[]
  windows: {
    address: string
    app: string
    title: string
    workspace: string
    focused: boolean
  }[]
}

export interface AudioDevice {
  name: string
  volume_percent: number
  muted: boolean
}

export interface Audio {
  output: AudioDevice | null
  input: AudioDevice | null
}

export interface Network {
  connectivity: 'full' | 'limited' | 'portal' | 'none' | 'unknown'
  connection: { name: string; kind: string; address: string | null } | null
  vpn: boolean
  wifi: {
    enabled: boolean
    network: string | null
    signal_percent: number | null
  } | null
}

export interface Service {
  name: string
  description: string
  state: string
  /** JARVIS leaves it alone, because the desktop depends on it. */
  protected: boolean
}

export interface Sections {
  hardware: Hardware
  apps: InstalledApp[]
  desktop: Desktop
  audio: Audio
  network: Network
  services: Service[]
}

export async function fetchSection<S extends keyof Sections>(
  section: S,
): Promise<Sections[S]> {
  return (await request(`/api/system/${section}`)).json()
}

export async function fetchRuns(): Promise<RunList> {
  return (await request('/api/tools/runs')).json()
}

/** The result is over, or `pending` and waiting for `decideRun`. */
export async function runTool(name: string, args: object): Promise<ToolRun> {
  return (await request(`/api/tools/${name}`, json('POST', args))).json()
}

export async function decideRun(
  id: string,
  approve: boolean,
): Promise<ToolRun> {
  const path = `/api/tools/runs/${encodeURIComponent(id)}`
  return (await request(path, json('POST', { approve }))).json()
}

/** Adds a run, or replaces what was known about it. */
export const withRun = (runs: ToolRun[], run: ToolRun): ToolRun[] =>
  runs.some((r) => r.id === run.id)
    ? runs.map((r) => (r.id === run.id ? run : r))
    : [...runs, run]

export const gibibytes = (bytes: number) => {
  const amount = bytes / 2 ** 30
  return `${amount.toFixed(amount < 100 ? 1 : 0)}\u00a0GiB`
}

export const share = (used: number, total: number) =>
  total > 0 ? (used / total) * 100 : 0

export const duration = (minutes: number) =>
  minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`
