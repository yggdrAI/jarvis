import { afterEach, expect, test, vi } from 'vitest'
import { sendMessage, type StreamEvent } from './api'

afterEach(() => vi.unstubAllGlobals())

function respondWith(chunks: Uint8Array[], status = 200) {
  const body = new ReadableStream({
    start(controller) {
      for (const chunk of chunks) controller.enqueue(chunk)
      controller.close()
    },
  })
  vi.stubGlobal('fetch', async () => new Response(body, { status }))
}

async function collect(signal = new AbortController().signal) {
  const events: StreamEvent[] = []
  const message = { id: 'm', replyId: 'r', content: 'hi' }
  for await (const event of await sendMessage('c', message, signal))
    events.push(event)
  return events
}

const encode = (text: string) => new TextEncoder().encode(text)
const done =
  '{"type":"done","reason":"stop","output_tokens":1,"tokens_per_second":2}\n'

test('reads events from chunks split at any byte', async () => {
  const bytes = encode(`{"type":"content","text":"é🙂"}\n${done}`)
  for (let split = 1; split < bytes.length; split++) {
    respondWith([bytes.slice(0, split), bytes.slice(split)])
    const events = await collect()
    expect(events).toHaveLength(2)
    expect(events[0]).toEqual({ type: 'content', text: 'é🙂' })
  }
})

test('a stream that ends early is an error, not a short reply', async () => {
  respondWith([encode('{"type":"content","text":"Hi"}\n')])
  await expect(collect()).rejects.toMatchObject({ code: 'interrupted' })
})

test('passes on errors from the API, before and during a reply', async () => {
  respondWith([encode('{"error":{"code":"model_not_found","message":"m"}}')], 502)
  await expect(collect()).rejects.toMatchObject({ code: 'model_not_found' })
  respondWith([encode('{"type":"error","code":"provider_failed","message":"m"}\n')])
  await expect(collect()).rejects.toMatchObject({ code: 'provider_failed' })
})

test('recognises an API that is down, directly or behind the proxy', async () => {
  respondWith([], 500)
  await expect(collect()).rejects.toMatchObject({ code: 'api_unreachable' })
  vi.stubGlobal('fetch', () => Promise.reject(new TypeError('failed')))
  await expect(collect()).rejects.toMatchObject({ code: 'api_unreachable' })
})

test('an abort is not reported as an API failure', async () => {
  const abort = new DOMException('stopped', 'AbortError')
  vi.stubGlobal('fetch', () => Promise.reject(abort))
  await expect(collect(AbortSignal.abort())).rejects.toBe(abort)
})
