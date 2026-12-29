import { expect, test } from 'vitest'
import {
  groupByAge,
  mergeList,
  mergeLoaded,
  modelLabel,
  titleFrom,
  type Conversation,
  type Message,
} from './conversations'

const message = (content: string, extra: Partial<Message> = {}): Message => ({
  id: content,
  role: 'user',
  content,
  status: 'done',
  ...extra,
})

const conversation = (id: string, updatedAt = 0): Conversation => ({
  id,
  title: id,
  updatedAt,
  messages: [message('hi')],
})

test('titles are one line and never split a character', () => {
  expect(titleFrom('  one\n two ')).toBe('one two')
  expect(titleFrom('🙂'.repeat(80))).toBe(`${'🙂'.repeat(60)}…`)
})

test('groups by calendar day, newest first', () => {
  const at = (day: number, hour: number) =>
    new Date(2026, 5, day, hour).getTime()
  const groups = groupByAge(
    [
      conversation('old', at(1, 9)),
      conversation('late yesterday', at(14, 23)),
      conversation('early', at(15, 0)),
      conversation('now', at(15, 8)),
    ],
    new Date(2026, 5, 15, 9),
  )
  expect(groups.map((g) => [g.label, g.conversations.map((c) => c.id)])).toEqual(
    [
      ['Today', ['now', 'early']],
      ['Yesterday', ['late yesterday']],
      ['Older', ['old']],
    ],
  )
})

test('formats model names', () => {
  expect(modelLabel('qwen3:4b')).toBe('Qwen3 4B')
  expect(modelLabel('llama3.2:latest')).toBe('Llama3.2')
  expect(modelLabel('mistral')).toBe('Mistral')
})

const reply = (extra: Partial<Message>) =>
  message('r', { role: 'assistant', ...extra })

test('the server list adds, updates and removes conversations', () => {
  const merged = mergeList(
    [
      conversation('same', 1),
      conversation('changed', 1),
      conversation('deleted elsewhere', 1),
      { ...conversation('never saved', 1), unsaved: true },
      conversation('generating', 1),
    ],
    [
      { id: 'same', title: 'same', updatedAt: 1 },
      { id: 'changed', title: 'New title', updatedAt: 2 },
      { id: 'new', title: 'new', updatedAt: 3 },
    ],
    'generating',
  )
  expect(merged.map((c) => c.id)).toEqual([
    'same',
    'changed',
    'new',
    'never saved',
    'generating',
  ])
  expect(merged[0].stale).toBeFalsy()
  expect(merged[1]).toMatchObject({ title: 'New title', stale: true })
  expect(merged[1].messages).toHaveLength(1)
  expect(merged[2].messages).toBeNull()
})

test("reloading keeps an unsent message but never repeats a stored one", () => {
  const unsent = message('q', { unsent: true })
  const local = {
    ...conversation('a'),
    messages: [message('hi'), unsent, reply({ status: 'error' })],
  }
  const lost = mergeLoaded(local, conversation('a'))
  expect(lost.messages?.map((m) => m.id)).toEqual(['hi', 'q', 'r'])

  const stored = { ...conversation('a'), messages: [message('hi'), message('q')] }
  expect(mergeLoaded(local, stored)).toEqual(stored)
})
