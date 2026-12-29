// @vitest-environment jsdom
import { cleanup, render, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, expect, test, vi } from 'vitest'

interface StoredMessage {
  id: string
  role: string
  content: string
  status: string
  created_at: number
}

interface Stored {
  id: string
  title: string
  created_at: number
  updated_at: number
  messages: StoredMessage[]
}

/** A computer without audio. */
const SYSTEM: Record<string, unknown> = {
  hardware: {
    cpu: { name: 'CPU', threads: 16, usage_percent: 12.4, temperature_c: 51 },
    memory: {
      used_bytes: 8 * 2 ** 30,
      total_bytes: 16 * 2 ** 30,
      swap_used_bytes: 0,
      swap_total_bytes: 0,
    },
    gpus: [
      {
        name: 'RTX 4060',
        asleep: true,
        usage_percent: null,
        memory_used_bytes: null,
        memory_total_bytes: null,
        temperature_c: null,
        power_watts: null,
      },
    ],
    disks: [],
    battery: null,
  },
  desktop: {
    monitors: [],
    workspaces: [
      { name: '1', monitor: 'eDP-1', windows: 1, active: true },
      { name: '2', monitor: 'eDP-1', windows: 0, active: false },
      { name: 'special:x', monitor: 'eDP-1', windows: 0, active: false },
    ],
    windows: [
      { address: '0x1', app: 'editor', title: 'Notes', workspace: '1', focused: true },
    ],
  },
  apps: [
    { id: 'editor', name: 'Editor', description: 'Edit text', windows: ['0x1'] },
    { id: 'maps', name: 'Maps', description: 'Find places', windows: [] },
  ],
  network: { connectivity: 'full', connection: null, vpn: false, wifi: null },
  services: [
    { name: 'sync.service', description: 'Sync', state: 'active', protected: false },
    { name: 'dbus.service', description: 'Bus', state: 'active', protected: true },
  ],
}

/** Behaves like jarvis-api, and like it, outlives the page. */
class FakeServer {
  chats = new Map<string, Stored>()
  up = true
  /** Stands in for the cookie, which scripts never see. */
  paired = true
  /** When set, replies wait for it after their first words. */
  hold: Promise<void> | null = null
  /** Runs of tools, newest first. */
  runs: Record<string, unknown>[] = []
  access = 'full'
  /** Something a reply asks for approval of before it goes on. */
  ask: Record<string, unknown> | null = null
  private decided = () => {}

  run(tool: string, status: string, more = {}) {
    const run = {
      id: crypto.randomUUID(),
      tool,
      summary: `Do ${tool}`,
      risk: 'reversible',
      origin: 'user',
      message_id: null,
      status,
      error: null,
      created_at: 1,
      ...more,
    }
    this.runs.unshift(run)
    return run
  }

  private system(path: string, body: Record<string, unknown>) {
    const [, , area, name, id] = path.split('/')
    if (area === 'system') {
      const data = SYSTEM[name]
      return data
        ? Response.json(data)
        : Response.json(
            { error: { code: 'unavailable', message: `No ${name} here.` } },
            { status: 503 },
          )
    }
    if (name !== 'runs') {
      const pending = name === 'close_window'
      const run = this.run(name, pending ? 'pending' : 'done', {
        args: body,
        ...(pending && { detail: 'Notes (editor)', risk: 'destructive' }),
      })
      return Response.json(run)
    }
    if (!id) return Response.json({ access: this.access, runs: this.runs })
    const run = this.runs.find((r) => r.id === id)!
    run.status = body.approve ? 'done' : 'denied'
    this.decided()
    return Response.json(run)
  }

  /** Requests to refuse, as "METHOD". */
  broken = new Set<string>()

  add(title: string, ...contents: string[]) {
    const id = crypto.randomUUID()
    this.chats.set(id, {
      id,
      title,
      created_at: 1,
      updated_at: this.chats.size + 1,
      messages: contents.map((content, i) => ({
        id: crypto.randomUUID(),
        role: i % 2 ? 'assistant' : 'user',
        content,
        status: 'done',
        created_at: 1,
      })),
    })
  }

  fetch = async (path: string, init: RequestInit = {}): Promise<Response> => {
    const method = init.method ?? 'GET'
    const body = init.body ? JSON.parse(init.body as string) : {}
    const fail = (status: number, code: string) =>
      Response.json({ error: { code, message: `Failed: ${code}` } }, { status })
    if (!this.up) throw new TypeError('connection refused')
    if (path === '/api/auth/pair') {
      if (body.code !== 'GOOD-CODE') return fail(403, 'invalid_code')
      this.paired = true
      return Response.json({ device_id: 'd', expires_at: 1 })
    }
    if (!this.paired) return fail(401, 'unauthorized')
    if (path === '/api/auth/unpair') {
      this.paired = false
      return new Response(null, { status: 204 })
    }
    if (path === '/api/status')
      return Response.json({
        provider: 'fake',
        model: 'qwen3:4b',
        local: true,
        model_status: { available: true, loaded: true, gpu_percent: 100 },
        error: null,
      })
    if (/^\/api\/(system|tools)\//.test(path)) return this.system(path, body)
    if (this.broken.has(method)) return fail(500, 'storage_failed')
    if (path === '/api/conversations/import') {
      this.chats.set(body.id, body)
      return Response.json({ imported: true })
    }
    if (path === '/api/conversations' && method === 'GET')
      return Response.json({ conversations: [...this.chats.values()] })
    if (path === '/api/conversations') {
      const chat = { ...body, created_at: 1, updated_at: Date.now(), messages: [] }
      this.chats.set(body.id, chat)
      return Response.json(chat)
    }
    const [, , , id, messages] = path.split('/')
    const chat = this.chats.get(id)
    if (!chat) return fail(404, 'not_found')
    if (messages) return this.reply(chat, body)
    if (method === 'DELETE') {
      this.chats.delete(id)
      return new Response(null, { status: 204 })
    }
    if (method === 'PATCH') chat.title = body.title
    return Response.json(chat)
  }

  private reply(
    chat: Stored,
    body: { id: string; reply_id: string; content: string },
  ) {
    const known = chat.messages.findIndex((m) => m.id === body.id)
    if (known >= 0) chat.messages.length = known
    chat.updated_at = Date.now()
    const stored = {
      id: body.reply_id,
      role: 'assistant',
      content: '',
      status: 'streaming',
      created_at: 1,
    }
    chat.messages.push(
      { id: body.id, role: 'user', content: body.content, status: 'done', created_at: 1 },
      stored,
    )
    const { hold, ask } = this
    const approval = new Promise<void>((resolve) => (this.decided = resolve))
    const line = (value: object) =>
      new TextEncoder().encode(`${JSON.stringify(value)}\n`)
    return new Response(
      new ReadableStream({
        async start(controller) {
          if (ask) {
            controller.enqueue(line({ type: 'tool', run: ask }))
            await approval
            controller.enqueue(line({ type: 'tool', run: ask }))
          }
          controller.enqueue(line({ type: 'content', text: 'Echo: ' }))
          await hold
          controller.enqueue(line({ type: 'content', text: body.content }))
          Object.assign(stored, {
            content: `Echo: ${body.content}`,
            status: 'done',
          })
          controller.enqueue(
            line({
              type: 'done',
              reason: 'stop',
              output_tokens: 2,
              tokens_per_second: 1,
            }),
          )
          controller.close()
        },
      }),
    )
  }
}

let server: FakeServer
let user: ReturnType<typeof userEvent.setup>

beforeEach(() => {
  localStorage.clear()
  server = new FakeServer()
  user = userEvent.setup()
  vi.stubGlobal('fetch', server.fetch)
  vi.stubGlobal('matchMedia', () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }))
})

afterEach(() => {
  cleanup()
  vi.unstubAllGlobals()
})

/** Renders the app from scratch, as loading the page does. */
async function open() {
  cleanup()
  const { default: App } = await import('./App')
  render(<App />)
  await waitFor(() => expect(sidebar().queryByText(/Loading/)).toBeNull())
}

const sidebar = () => within(screen.getByRole('navigation'))
const chat = () => within(screen.getByRole('region', { name: 'Conversation' }))
const titles = () =>
  sidebar()
    .queryAllByRole('listitem')
    .map((row) => within(row).getAllByRole('button')[0].textContent)
const send = (text: string) =>
  user.type(screen.getByLabelText('Message JARVIS'), `${text}{Enter}`)
const pick = (title: string) =>
  user.click(sidebar().getByRole('button', { name: title }))

test('a chat is listed at once, streams, and survives a reload', async () => {
  let release = () => {}
  server.hold = new Promise((resolve) => (release = resolve))
  await open()
  await send('hello')
  expect(titles()).toEqual(['hello'])
  await chat().findByText('Echo:')
  expect(screen.getByRole('button', { name: 'Stop reply' })).toBeDefined()
  release()
  await chat().findByText('Echo: hello')
  await screen.findByRole('button', { name: 'Send message' })
  expect(chat().getAllByText(/hello/)).toHaveLength(2)

  await open()
  expect(titles()).toEqual(['hello'])
  await pick('hello')
  await chat().findByText('Echo: hello')
  expect(chat().getAllByText(/hello/)).toHaveLength(2)
  expect(Object.keys(localStorage).join()).not.toContain('conversation')
})

test('chats stay separate and in order', async () => {
  server.add('Birds', 'heron?', 'a bird', 'owl?', 'also a bird')
  server.add('Trees', 'oak?', 'a tree')
  await open()
  expect(titles()).toEqual(['Trees', 'Birds'])

  await pick('Birds')
  await chat().findByText('heron?')
  const text = screen.getByRole('region', { name: 'Conversation' }).textContent!
  const order = ['heron?', 'a bird', 'owl?', 'also a bird'].map((t) =>
    text.indexOf(t),
  )
  expect(order).toEqual(order.toSorted((a, b) => a - b))
  expect(chat().queryByText('oak?')).toBeNull()

  await pick('Trees')
  await chat().findByText('oak?')
  expect(chat().queryByText('heron?')).toBeNull()
  await send('elm?')
  await chat().findByText('Echo: elm?')
  const [birds, trees] = [...server.chats.values()]
  expect(birds.messages).toHaveLength(4)
  expect(trees.messages).toHaveLength(4)
})

test('renaming and deleting persist', async () => {
  server.add('Old name', 'q', 'a')
  server.add('Unwanted', 'q', 'a')
  await open()

  await user.click(sidebar().getByRole('button', { name: 'Rename Old name' }))
  await user.keyboard('New name{Enter}')
  expect(titles()).toEqual(['Unwanted', 'New name'])
  await user.click(sidebar().getByRole('button', { name: 'Rename New name' }))
  await user.keyboard('Never mind{Escape}')
  expect(titles()).toEqual(['Unwanted', 'New name'])

  await user.click(sidebar().getByRole('button', { name: 'Delete Unwanted' }))
  expect(server.chats.size).toBe(2)
  await user.click(sidebar().getByRole('button', { name: 'Delete Unwanted' }))
  expect(titles()).toEqual(['New name'])

  await open()
  expect(titles()).toEqual(['New name'])
})

test('a failed rename or delete is undone and explained', async () => {
  server.add('Mine', 'q', 'a')
  await open()
  server.broken.add('PATCH').add('DELETE')
  await user.click(sidebar().getByRole('button', { name: 'Rename Mine' }))
  await user.keyboard('Other{Enter}')
  await screen.findByText(/Couldn't rename/)
  expect(titles()).toEqual(['Mine'])

  await user.click(sidebar().getByRole('button', { name: 'Delete Mine' }))
  await user.click(sidebar().getByRole('button', { name: 'Delete Mine' }))
  await screen.findByText(/Couldn't delete/)
  expect(titles()).toEqual(['Mine'])
})

test('a message sent while the API is down can be retried, once', async () => {
  await open()
  server.up = false
  await send('hello')
  await screen.findByRole('alert')
  expect(titles()).toEqual(['hello'])
  server.up = true
  await user.click(screen.getByRole('button', { name: 'Try again' }))
  await chat().findByText('Echo: hello')
  const [stored] = [...server.chats.values()]
  expect(stored.messages.map((m) => m.content)).toEqual(['hello', 'Echo: hello'])
})

test('a chat that cannot be loaded offers another try', async () => {
  server.add('Mine', 'question', 'a')
  await open()
  server.broken.add('GET')
  await pick('Mine')
  await screen.findByRole('alert')
  expect(
    screen.getByRole<HTMLButtonElement>('button', { name: 'Send message' })
      .disabled,
  ).toBe(true)
  server.broken.clear()
  await user.click(screen.getByRole('button', { name: 'Load again' }))
  await chat().findByText('question')
})

test('chats from the old browser storage are moved over', async () => {
  localStorage.setItem(
    'jarvis.conversation.x',
    JSON.stringify({
      id: 'x',
      title: 'From before',
      updatedAt: 5,
      messages: [{ id: 'm', role: 'user', content: 'old', status: 'done' }],
    }),
  )
  await open()
  expect(titles()).toEqual(['From before'])
  expect(localStorage.getItem('jarvis.conversation.x')).toBeNull()
  await pick('From before')
  await chat().findByText('old')
})

test('an unpaired browser sees nothing until it has a valid code', async () => {
  server.add('Private', 'q', 'a')
  server.paired = false
  const { default: App } = await import('./App')
  render(<App />)
  const input = await screen.findByLabelText('Pairing code')
  expect(screen.queryByText('Private')).toBeNull()

  await user.type(input, 'BAD{Enter}')
  expect((await screen.findByRole('alert')).textContent).toBe(
    'Failed: invalid_code',
  )
  await user.clear(input)
  await user.type(input, 'GOOD-CODE{Enter}')
  await waitFor(() => expect(titles()).toEqual(['Private']))
  expect(JSON.stringify({ ...localStorage })).not.toContain('CODE')
  expect(sessionStorage).toHaveLength(0)
})

test('unpairing asks first, then hides the chats', async () => {
  server.add('Private', 'q', 'a')
  await open()
  await user.click(screen.getByRole('button', { name: 'Unpair this browser' }))
  expect(server.paired).toBe(true)
  await user.click(screen.getByRole('button', { name: 'Unpair' }))
  await screen.findByLabelText('Pairing code')
  expect(server.paired).toBe(false)
  expect(screen.queryByText('Private')).toBeNull()
})

test('losing access brings back the pairing screen', async () => {
  server.add('Private', 'q', 'a')
  await open()
  server.paired = false
  // The app checks when its tab is looked at again, and every few seconds.
  document.dispatchEvent(new Event('visibilitychange'))
  await screen.findByLabelText('Pairing code')
  expect(screen.queryByText('Private')).toBeNull()
})

const openSystem = () =>
  user.click(sidebar().getByRole('button', { name: 'Command center' }))
const section = async (name: string) =>
  within(await screen.findByRole('region', { name }))

test('a reply waits until its action is approved', async () => {
  server.ask = server.run('trash_file', 'pending', {
    origin: 'model',
    summary: 'Move ~/a to the trash',
  })
  await open()
  await send('clean up')
  await chat().findByText('Move ~/a to the trash?')
  expect(chat().queryByText(/Echo/)).toBeNull()
  await user.click(chat().getByRole('button', { name: 'Approve' }))
  await chat().findByText('Echo: clean up')
  expect(server.runs[0].status).toBe('done')
  expect(chat().queryByRole('button', { name: 'Approve' })).toBeNull()
  expect(chat().getByText('Move ~/a to the trash')).toBeDefined()
})

test('the command center shows what there is and what is missing', async () => {
  await open()
  await openSystem()
  const hardware = await section('Hardware')
  const cpu = await hardware.findByRole('meter', { name: 'Processor' })
  expect(cpu.getAttribute('aria-valuenow')).toBe('12')
  expect(hardware.getByText('Asleep')).toBeDefined()
  expect(hardware.queryByText('Battery')).toBeNull()
  await (await section('Audio')).findByText('No audio here.')
  const network = await section('Network')
  await network.findByText('Connected to the internet')
  expect(network.queryByRole('button')).toBeNull()

  const apps = await section('Applications')
  await user.type(await apps.findByLabelText('Find an app'), 'places')
  expect(apps.getAllByRole('listitem')).toHaveLength(1)
  await user.click(apps.getByRole('button', { name: 'Start Maps' }))
  expect(server.runs[0]).toMatchObject({ tool: 'launch_app', args: { app_id: 'maps' } })
  await (await section('History')).findByText('Do launch_app')
})

test('closing a window needs approval in the command center', async () => {
  await open()
  await openSystem()
  const windows = await section('Windows and workspaces')
  await user.click(await windows.findByRole('button', { name: 'Close Notes' }))
  await screen.findByText('Notes (editor)')
  expect(server.runs[0].status).toBe('pending')
  await user.click(screen.getByRole('button', { name: 'Deny' }))
  await waitFor(() =>
    expect(screen.queryByRole('button', { name: 'Deny' })).toBeNull(),
  )
  expect(server.runs[0].status).toBe('denied')
})

test('services the desktop depends on have no controls', async () => {
  await open()
  await openSystem()
  const services = await section('Your services')
  await services.findByRole('button', { name: 'Stop sync.service' })
  expect(services.getByText('Bus')).toBeDefined()
  expect(services.queryByRole('button', { name: 'Stop dbus.service' })).toBeNull()
})

test('read-only access offers no controls', async () => {
  server.access = 'read-only'
  await open()
  await openSystem()
  const services = await section('Your services')
  await services.findByText('Sync')
  expect(services.queryByRole('button')).toBeNull()
  const apps = await section('Applications')
  await apps.findByText('Maps')
  expect(apps.queryByRole('button')).toBeNull()
})

test('chats and the command center can be switched between', async () => {
  server.add('Birds', 'owl?', 'a bird')
  await open()
  await openSystem()
  await section('Hardware')
  await pick('Birds')
  await chat().findByText('owl?')
  expect(screen.queryByRole('region', { name: 'Hardware' })).toBeNull()
})
