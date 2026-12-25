'use strict'

const test = require('node:test')
const assert = require('node:assert/strict')
const path = require('node:path')
const { pathToFileURL } = require('node:url')

async function loadIme() {
  const modPath = pathToFileURL(
    path.resolve(__dirname, '../frontend/src/lib/ime.ts'),
  ).href
  return import(modPath)
}

for (const surface of ['panel', 'window']) {
  test(`${surface}: composition does not search intermediate Japanese text`, async () => {
    const ime = await loadIme()
    let state = ime.createImeState('')
    const started = ime.startComposition(state)
    assert.equal(started.shouldCancelInFlight, true)
    state = started.state

    state = ime.updateComposition(state, 'にほ')
    assert.equal(state.displayValue, 'にほ')
    assert.equal(state.committedValue, '')

    const mid = ime.handleInputChange(state, { value: 'にほん', isComposing: true })
    assert.equal(mid.commitQuery, null)
    assert.equal(mid.state.displayValue, 'にほん')
  })

  test(`${surface}: committed text searches once (final input first: false)`, async () => {
    const ime = await loadIme()
    let state = ime.createImeState('')
    state = ime.startComposition(state).state
    state = ime.handleInputChange(state, { value: 'にほん', isComposing: true }).state

    const ended = ime.endComposition(state, '日本')
    assert.equal(ended.commitQuery, '日本')
    assert.equal(ended.state.composing, false)

    // Subsequent synthetic non-composing input carrying the same value must not re-commit
    const trailing = ime.handleInputChange(ended.state, {
      value: '日本',
      isComposing: false,
    })
    assert.equal(trailing.commitQuery, null)
  })

  test(`${surface}: committed text searches once (final input first: true)`, async () => {
    const ime = await loadIme()
    let state = ime.createImeState('')
    state = ime.startComposition(state).state

    // Some WebViews clear composing in input event before compositionend fires
    const forced = ime.endComposition(state, '日本')
    assert.equal(forced.commitQuery, '日本')

    const trailingEnd = ime.endComposition(forced.state, '日本')
    assert.equal(trailingEnd.commitQuery, null)
  })

  test(`${surface}: composition cancels the previous query generation`, async () => {
    const ime = await loadIme()
    let state = ime.createImeState('alpha')
    const gen0 = state.generation
    const started = ime.startComposition(state)
    assert.equal(started.shouldCancelInFlight, true)
    assert.equal(started.state.generation, gen0 + 1)
    assert.equal(ime.startComposition(started.state).shouldCancelInFlight, false)
  })

  test(`${surface}: late results do not interrupt active composition`, async () => {
    const ime = await loadIme()
    let state = ime.createImeState('prev')
    state = ime.startComposition(state).state
    state = ime.updateComposition(state, 'zhongwen')

    assert.equal(ime.shouldApplySnapshot(state.generation, state.generation, state.composing), false)
    const synced = ime.syncExternalQuery(state, 'prev')
    assert.equal(synced.displayValue, 'zhongwen')
  })

  test(`${surface}: stale snapshot generation is ignored even after composition`, async () => {
    const ime = await loadIme()
    assert.equal(ime.shouldApplySnapshot(4, 3, false), false)
    assert.equal(ime.shouldApplySnapshot(4, 4, false), true)
    assert.equal(ime.shouldApplySnapshot(4, 5, false), true)
  })

  test(`${surface}: cancelled composition keeps previous query cleanly`, async () => {
    const ime = await loadIme()
    let state = ime.createImeState('invoice')
    state = ime.startComposition(state).state
    state = ime.updateComposition(state, 'x')
    const ended = ime.endComposition(state, 'invoice')
    assert.equal(ended.commitQuery, null)
    assert.equal(ended.state.displayValue, 'invoice')
    assert.equal(ended.state.composing, false)
  })

  test(`${surface}: ordinary typing and Enter/Escape IME guards work`, async () => {
    const ime = await loadIme()
    let state = ime.createImeState('')
    const typed = ime.handleInputChange(state, { value: 'architecture', isComposing: false })
    assert.equal(typed.commitQuery, 'architecture')

    assert.equal(ime.isEnterBlockedByIme({ key: 'Enter', isComposing: true }, false), true)
    assert.equal(ime.isEnterBlockedByIme({ key: 'Enter', keyCode: 229 }, false), true)
    assert.equal(ime.isEnterBlockedByIme({ key: 'Enter' }, true), true)
    assert.equal(ime.isEnterBlockedByIme({ key: 'Enter' }, false), false)

    assert.equal(ime.isEscapeBlockedByIme({ key: 'Escape', isComposing: true }, false), true)
    assert.equal(ime.isEscapeBlockedByIme({ key: 'Escape', keyCode: 229 }, false), true)
    assert.equal(ime.isEscapeBlockedByIme({ key: 'Escape' }, true), true)
    assert.equal(ime.isEscapeBlockedByIme({ key: 'Escape' }, false), false)
  })
}
