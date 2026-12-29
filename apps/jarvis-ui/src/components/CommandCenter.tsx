import {
  LogOut,
  Mic,
  MicOff,
  Play,
  RotateCw,
  Square,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react'
import {
  useCallback,
  useState,
  type CSSProperties,
  type ReactNode,
} from 'react'
import { usePolled, type Polled } from '../hooks/usePolled'
import { ApiError } from '../lib/api'
import {
  duration,
  fetchRuns,
  fetchSection,
  gibibytes,
  runTool,
  share,
  type AudioDevice,
  type Hardware,
  type Sections,
  type ToolRun,
} from '../lib/system'
import { IconButton } from './IconButton'
import { ToolRunRow } from './ToolRunRow'

/** Null where JARVIS may only look. */
type Act = ((tool: string, args: object) => Promise<void>) | null

interface SectionProps {
  /** Changes when something was done, so that results show at once. */
  revision: number
  act: Act
}

export function CommandCenter() {
  const [revision, setRevision] = useState(0)
  const [problem, setProblem] = useState<string | null>(null)
  const { data: log, error } = usePolled(fetchRuns, 2000, revision)

  const settled = useCallback((run: ToolRun) => {
    setProblem(
      run.status === 'failed' ? `${run.summary}: ${run.error ?? 'failed'}` : null,
    )
    setRevision((n) => n + 1)
  }, [])

  const act = useCallback(
    async (tool: string, args: object) => {
      try {
        settled(await runTool(tool, args))
      } catch (error) {
        setProblem(
          error instanceof ApiError ? error.message : 'Something went wrong.',
        )
      }
    },
    [settled],
  )

  if (!log)
    return (
      <p role="status" className="px-5 pt-6 text-sm text-muted sm:px-7">
        {error ?? 'Loading'}
      </p>
    )
  if (log.access === 'off')
    return (
      <p className="px-5 pt-6 text-sm text-muted sm:px-7">
        JARVIS has no access to this computer, because it was started with
        JARVIS_TOOLS set to off.
      </p>
    )

  const props = { revision, act: log.access === 'full' ? act : null }
  const pending = log.runs.filter((run) => run.status === 'pending')
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="relative min-h-0 flex-1 overflow-y-auto px-4 sm:px-6">
        <div className="mx-auto flex max-w-6xl flex-col gap-9 pt-4 pb-10">
          {log.access === 'read-only' && (
            <p className="text-sm text-muted">
              JARVIS may look but not change anything, because it was started
              with JARVIS_TOOLS set to read-only.
            </p>
          )}
          <HardwareSection revision={revision} />
          <div className="grid gap-9 lg:grid-cols-2">
            <DesktopSection {...props} />
            <div className="flex flex-col gap-9">
              <AudioSection {...props} />
              <NetworkSection {...props} />
            </div>
            <AppsSection {...props} />
            <ServicesSection {...props} />
          </div>
          <History runs={log.runs.filter((run) => run.status !== 'pending')} />
        </div>
      </div>
      {(pending.length > 0 || problem) && (
        <div className="max-h-[45%] shrink-0 overflow-y-auto border-t border-line bg-panel px-4 py-3 sm:px-6">
          <div className="mx-auto max-w-3xl">
            {problem && (
              <p role="alert" className="flex items-center gap-2 text-sm text-danger">
                <span className="min-w-0 flex-1 wrap-anywhere">{problem}</span>
                <IconButton
                  icon={X}
                  label="Dismiss"
                  onClick={() => setProblem(null)}
                />
              </p>
            )}
            <ul aria-label="Waiting for approval" className="flex flex-col gap-2">
              {pending.map((run) => (
                <ToolRunRow key={run.id} run={run} onDecided={settled} />
              ))}
            </ul>
          </div>
        </div>
      )}
    </div>
  )
}

function useSection<S extends keyof Sections>(
  section: S,
  intervalMs: number,
  revision: number,
) {
  const load = useCallback(() => fetchSection(section), [section])
  return usePolled(load, intervalMs, revision)
}

function Section<T>({
  title,
  aside,
  source,
  children,
}: {
  title: string
  aside?: ReactNode
  source: Polled<T>
  children: (data: T) => ReactNode
}) {
  return (
    <section aria-label={title} className="min-w-0">
      <div className="mb-3 flex min-h-8 items-center justify-between gap-3">
        <h2 className="text-sm font-medium">{title}</h2>
        {source.data && aside}
      </div>
      {source.data ? (
        children(source.data)
      ) : (
        <p className="text-sm text-muted">{source.error ?? 'Loading'}</p>
      )}
    </section>
  )
}

const LIST = 'relative max-h-80 overflow-y-auto rounded-xl border border-line bg-panel p-1.5'
const ROW =
  'flex min-h-11 items-center gap-1 rounded-lg py-1 pr-1 pl-3 text-sm hover:bg-hover'

function Filter({
  label,
  value,
  onChange,
}: {
  label: string
  value: string
  onChange: (value: string) => void
}) {
  return (
    <input
      type="search"
      aria-label={label}
      placeholder={label}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      className="w-48 min-w-0 rounded-lg border border-line bg-raised px-3 py-1.5 text-sm outline-none placeholder:text-faint focus:border-accent"
    />
  )
}

function Nothing({ children }: { children: ReactNode }) {
  return <p className="px-3 py-2.5 text-sm text-faint">{children}</p>
}

// Hardware

function Reading({
  label,
  percent,
  value,
  notes,
}: {
  label: string
  percent: number | null
  value?: string
  notes: (string | null | false)[]
}) {
  const known = notes.filter(Boolean)
  return (
    <div className="flex min-w-0 flex-col rounded-xl border border-line bg-panel px-4 py-3.5">
      <p className="truncate text-sm text-muted" title={label}>
        {label}
      </p>
      <p className="mt-1 text-2xl font-medium tracking-tight tabular-nums">
        {value ?? (percent === null ? 'Unknown' : `${Math.round(percent)}%`)}
      </p>
      {percent !== null && (
        <div
          role="meter"
          aria-label={label}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(percent)}
          className="mt-2.5 h-1.5 overflow-hidden rounded-full bg-hover"
        >
          <div
            className="h-full rounded-full bg-accent transition-[width] duration-500"
            style={{ width: `${Math.min(100, Math.max(0, percent))}%` }}
          />
        </div>
      )}
      <p className="mt-2.5 text-xs leading-relaxed text-faint tabular-nums">
        {known.join(', ')}
      </p>
    </div>
  )
}

const celsius = (value: number | null) =>
  value !== null && `${Math.round(value)}\u00a0°C`

function gpuReading(gpu: Hardware['gpus'][number]) {
  const { memory_used_bytes: used, memory_total_bytes: total } = gpu
  return (
    <Reading
      key={gpu.name}
      label={gpu.name}
      percent={gpu.asleep ? null : gpu.usage_percent}
      value={gpu.asleep ? 'Asleep' : undefined}
      notes={
        gpu.asleep
          ? ['Powered down to save energy']
          : [
              used !== null &&
                total !== null &&
                `${gibibytes(used)} of ${gibibytes(total)} memory`,
              celsius(gpu.temperature_c),
              gpu.power_watts !== null && `${Math.round(gpu.power_watts)}\u00a0W`,
            ]
      }
    />
  )
}

function HardwareSection({ revision }: { revision: number }) {
  return (
    <Section title="Hardware" source={useSection('hardware', 2000, revision)}>
      {({ cpu, memory, gpus, disks, battery }) => (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(10rem,1fr))] gap-3">
          <Reading
            label="Processor"
            percent={cpu.usage_percent}
            notes={[celsius(cpu.temperature_c), `${cpu.threads} threads`]}
          />
          <Reading
            label="Memory"
            percent={share(memory.used_bytes, memory.total_bytes)}
            notes={[
              `${gibibytes(memory.used_bytes)} of ${gibibytes(memory.total_bytes)}`,
              memory.swap_used_bytes > 0 &&
                `${gibibytes(memory.swap_used_bytes)} swapped`,
            ]}
          />
          {gpus.map(gpuReading)}
          {disks.map((disk) => (
            <Reading
              key={disk.mount}
              label={`Disk ${disk.mount}`}
              percent={share(disk.used_bytes, disk.total_bytes)}
              notes={[
                `${gibibytes(disk.used_bytes)} of ${gibibytes(disk.total_bytes)}`,
              ]}
            />
          ))}
          {battery && (
            <Reading
              label="Battery"
              percent={battery.percent}
              notes={[
                battery.state,
                battery.minutes_left !== null &&
                  `${duration(battery.minutes_left)} left`,
              ]}
            />
          )}
        </div>
      )}
    </Section>
  )
}

// Desktop

function DesktopSection({ revision, act }: SectionProps) {
  return (
    <Section
      title="Windows and workspaces"
      source={useSection('desktop', 2000, revision)}
    >
      {({ monitors, workspaces, windows }) => (
        <>
          <p className="mb-2.5 text-xs text-faint">
            {monitors
              .map(
                (m) =>
                  `${m.name}, ${m.width}×${m.height} at ${m.refresh_hz} Hz, workspace ${m.workspace}`,
              )
              .join('; ')}
          </p>
          <ul aria-label="Workspaces" className="mb-2.5 flex flex-wrap gap-1.5">
            {workspaces.map(({ name, windows: count, active }) => {
              // Special ones have no number and cannot be switched to.
              const number = /^[1-9]\d?$/.test(name) ? Number(name) : null
              return (
                <li key={name}>
                  <button
                    type="button"
                    disabled={!act || number === null || active}
                    aria-current={active ? 'true' : undefined}
                    title={`${count} ${count === 1 ? 'window' : 'windows'}`}
                    onClick={() =>
                      void act?.('switch_workspace', { workspace: number })
                    }
                    className={`min-w-9 rounded-lg border px-2.5 py-1.5 text-sm tabular-nums transition-colors ${
                      active
                        ? 'border-accent text-ink'
                        : 'border-line text-muted enabled:hover:bg-hover enabled:hover:text-ink'
                    }`}
                  >
                    {name}
                  </button>
                </li>
              )
            })}
          </ul>
          <ul aria-label="Windows" className={LIST}>
            {windows.length === 0 && <Nothing>No windows are open.</Nothing>}
            {windows.map((window) => (
              <li key={window.address} className={ROW}>
                <button
                  type="button"
                  disabled={!act}
                  title={window.title}
                  onClick={() =>
                    void act?.('focus_window', { address: window.address })
                  }
                  className="min-w-0 flex-1 text-left"
                >
                  <span className="block truncate">
                    {window.title || window.app}
                  </span>
                  <span className="block truncate text-xs text-faint">
                    {window.app}, workspace {window.workspace}
                    {window.focused && ', focused'}
                  </span>
                </button>
                {act && (
                  <IconButton
                    icon={X}
                    label={`Close ${window.title || window.app}`}
                    onClick={() =>
                      void act('close_window', { address: window.address })
                    }
                  />
                )}
              </li>
            ))}
          </ul>
        </>
      )}
    </Section>
  )
}

// Audio and network

function Device({
  label,
  target,
  device,
  act,
}: {
  label: string
  target: 'output' | 'input'
  device: AudioDevice
  act: Act
}) {
  // Set only while the slider is being moved.
  const [moving, setMoving] = useState<number | null>(null)
  const percent = moving ?? device.volume_percent
  const [on, off] = target === 'output' ? [Volume2, VolumeX] : [Mic, MicOff]
  const commit = async () => {
    if (moving === null) return
    if (moving !== device.volume_percent)
      await act?.('set_volume', { device: target, percent: moving })
    setMoving(null)
  }
  return (
    <li className="flex items-center gap-3 px-3 py-2">
      <IconButton
        icon={device.muted ? off : on}
        label={`${device.muted ? 'Unmute' : 'Mute'} ${label.toLowerCase()}`}
        disabled={!act}
        onClick={() =>
          void act?.('set_mute', { device: target, muted: !device.muted })
        }
        className={device.muted ? 'text-warn!' : ''}
      />
      <div className="min-w-0 flex-1 text-sm">
        <div className="flex justify-between gap-3">
          <span className="truncate" title={device.name}>
            {device.name}
          </span>
          <span className="shrink-0 text-muted tabular-nums">
            {device.muted ? 'Muted' : `${percent}%`}
          </span>
        </div>
        <input
          type="range"
          aria-label={`${label} volume`}
          min={0}
          max={100}
          value={Math.min(percent, 100)}
          disabled={!act}
          onChange={(event) => setMoving(Number(event.target.value))}
          onPointerUp={() => void commit()}
          onKeyUp={() => void commit()}
          onBlur={() => void commit()}
          style={{ '--level': `${Math.min(percent, 100)}%` } as CSSProperties}
          className="slider mt-1.5 block h-4 w-full"
        />
      </div>
    </li>
  )
}

function AudioSection({ revision, act }: SectionProps) {
  return (
    <Section title="Audio" source={useSection('audio', 3000, revision)}>
      {({ output, input }) => (
        <ul className="rounded-xl border border-line bg-panel py-1.5">
          {output && (
            <Device label="Speaker" target="output" device={output} act={act} />
          )}
          {input && (
            <Device label="Microphone" target="input" device={input} act={act} />
          )}
        </ul>
      )}
    </Section>
  )
}

const CONNECTIVITY: Record<Sections['network']['connectivity'], string> = {
  full: 'Connected to the internet',
  limited: 'Connected, but without internet',
  portal: 'This network wants you to sign in',
  none: 'Not connected',
  unknown: 'Connection state unknown',
}

function NetworkSection({ revision, act }: SectionProps) {
  return (
    <Section title="Network" source={useSection('network', 5000, revision)}>
      {({ connectivity, connection, vpn, wifi }) => (
        <div className="flex items-center gap-3 rounded-xl border border-line bg-panel px-4 py-3 text-sm">
          <div className="min-w-0 flex-1">
            <p>{CONNECTIVITY[connectivity]}</p>
            <p className="mt-0.5 text-xs wrap-anywhere text-faint">
              {[
                connection && `${connection.name} (${connection.kind})`,
                connection?.address,
                wifi?.signal_percent != null &&
                  `Wi-Fi signal ${wifi.signal_percent}%`,
                vpn && 'VPN active',
                wifi && !wifi.enabled && 'Wi-Fi is off',
              ]
                .filter(Boolean)
                .join(', ')}
            </p>
          </div>
          {wifi && act && (
            <button
              type="button"
              onClick={() => void act('set_wifi', { enabled: !wifi.enabled })}
              className="shrink-0 rounded-lg border border-line px-3 py-1.5 text-muted transition-colors hover:bg-hover hover:text-ink"
            >
              Turn Wi-Fi {wifi.enabled ? 'off' : 'on'}
            </button>
          )}
        </div>
      )}
    </Section>
  )
}

// Apps and services

const includes = (query: string, ...texts: (string | null)[]) =>
  texts.some((text) => text?.toLowerCase().includes(query.trim().toLowerCase()))

function AppsSection({ revision, act }: SectionProps) {
  const [query, setQuery] = useState('')
  return (
    <Section
      title="Applications"
      aside={<Filter label="Find an app" value={query} onChange={setQuery} />}
      source={useSection('apps', 5000, revision)}
    >
      {(apps) => {
        const shown = apps
          .filter((app) => includes(query, app.name, app.id, app.description))
          .toSorted(
            (a, b) => Number(b.windows.length > 0) - Number(a.windows.length > 0),
          )
        return (
          <ul aria-label="Applications" className={LIST}>
            {shown.length === 0 && <Nothing>No app matches.</Nothing>}
            {shown.map((app) => (
              <li key={app.id} className={ROW}>
                <div className="min-w-0 flex-1">
                  <p className="truncate">{app.name}</p>
                  <p className="truncate text-xs text-faint">
                    {app.windows.length > 0
                      ? `Running, ${app.windows.length} ${app.windows.length === 1 ? 'window' : 'windows'}`
                      : app.description}
                  </p>
                </div>
                {act && (
                  <IconButton
                    icon={Play}
                    label={`Start ${app.name}`}
                    onClick={() => void act('launch_app', { app_id: app.id })}
                  />
                )}
                {act && app.windows.length > 0 && (
                  <IconButton
                    icon={LogOut}
                    label={`Quit ${app.name}`}
                    onClick={() => void act('quit_app', { app_id: app.id })}
                  />
                )}
              </li>
            ))}
          </ul>
        )
      }}
    </Section>
  )
}

const SERVICE_COLOUR: Record<string, string> = {
  active: 'text-ok',
  failed: 'text-danger',
}

function ServicesSection({ revision, act }: SectionProps) {
  const [query, setQuery] = useState('')
  const control = (service: string, action: string) =>
    void act?.('control_service', { service, action })
  return (
    <Section
      title="Your services"
      aside={
        <Filter label="Find a service" value={query} onChange={setQuery} />
      }
      source={useSection('services', 5000, revision)}
    >
      {(services) => {
        const shown = services
          .filter((s) => includes(query, s.name, s.description))
          .toSorted(
            (a, b) => Number(b.state === 'failed') - Number(a.state === 'failed'),
          )
        return (
          <ul aria-label="Services" className={LIST}>
            {shown.length === 0 && <Nothing>No service matches.</Nothing>}
            {shown.map(({ name, description, state, protected: locked }) => (
              <li key={name} className={ROW}>
                <div className="min-w-0 flex-1">
                  <p className="truncate" title={name}>
                    {description || name}
                  </p>
                  <p className="truncate text-xs text-faint">
                    <span className={SERVICE_COLOUR[state]}>{state}</span>, {name}
                  </p>
                </div>
                {act &&
                  !locked &&
                  (state === 'active' ? (
                    <>
                      <IconButton
                        icon={RotateCw}
                        label={`Restart ${name}`}
                        onClick={() => control(name, 'restart')}
                      />
                      <IconButton
                        icon={Square}
                        label={`Stop ${name}`}
                        onClick={() => control(name, 'stop')}
                      />
                    </>
                  ) : (
                    <IconButton
                      icon={Play}
                      label={`Start ${name}`}
                      onClick={() => control(name, 'start')}
                    />
                  ))}
              </li>
            ))}
          </ul>
        )
      }}
    </Section>
  )
}

function History({ runs }: { runs: ToolRun[] }) {
  return (
    <section aria-label="History">
      <h2 className="mb-3 text-sm font-medium">History</h2>
      <ul className={`${LIST} flex flex-col gap-2.5 px-4! py-3!`}>
        {runs.length === 0 && (
          <li className="text-sm text-faint">
            What JARVIS does on this computer will be listed here.
          </li>
        )}
        {runs.map((run) => (
          <ToolRunRow
            key={run.id}
            run={run}
            time={`${run.origin === 'model' ? 'JARVIS' : 'You'}, ${new Date(
              run.created_at,
            ).toLocaleString([], { dateStyle: 'short', timeStyle: 'short' })}`}
          />
        ))}
      </ul>
    </section>
  )
}
