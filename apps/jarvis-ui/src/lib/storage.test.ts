// @vitest-environment jsdom
import { beforeEach, expect, test } from 'vitest'
import { ApiError, type ImportPayload } from './api'
import { moveToServer } from './storage'

const key = (id: string) => `jarvis.conversation.${id}`

beforeEach(() => {
  localStorage.clear()
  localStorage.setItem('jarvis.theme', 'light')
  for (const id of ['a', 'b'])
    localStorage.setItem(
      key(id),
      JSON.stringify({
        id,
        title: `Chat ${id}`,
        updatedAt: 1234,
        messages: [
          { id: `${id}1`, role: 'user', content: 'q', status: 'done' },
          {
            id: `${id}2`,
            role: 'assistant',
            content: 'half',
            status: 'streaming',
            thinkingMs: 1234.56,
          },
        ],
      }),
    )
})

test('moves every conversation and leaves other settings alone', async () => {
  const sent: ImportPayload[] = []
  expect(
    await moveToServer(localStorage, async (p) => void sent.push(p)),
  ).toBe(0)
  expect(sent.map((p) => p.id).sort()).toEqual(['a', 'b'])
  expect(sent[0]).toMatchObject({ created_at: 1234, updated_at: 1234 })
  expect(sent[0].messages[1]).toMatchObject({
    status: 'stopped',
    thinking_ms: 1235,
    created_at: 1234,
  })
  expect(Object.keys(localStorage)).toEqual(['jarvis.theme'])
})

test('keeps everything not yet confirmed when the server goes away', async () => {
  const down = new ApiError({ code: 'api_unreachable', message: 'down' })
  await expect(
    moveToServer(localStorage, () => Promise.reject(down)),
  ).rejects.toBe(down)
  expect(localStorage.length).toBe(3)
})

test('keeps and counts what the server refuses or cannot be read', async () => {
  localStorage.setItem(key('broken'), '{"id":')
  const refused = new ApiError({ code: 'invalid_request', message: 'no' })
  const failed = await moveToServer(localStorage, async (p) => {
    if (p.id === 'a') throw refused
  })
  expect(failed).toBe(2)
  expect(localStorage.getItem(key('a'))).not.toBeNull()
  expect(localStorage.getItem(key('broken'))).not.toBeNull()
  expect(localStorage.getItem(key('b'))).toBeNull()
})
