import { describe, expect, it } from 'vitest'
import { en } from '@/i18n/en'
import { formatTemplate, translate } from '@/i18n'
import { zhHans } from '@/i18n/zh-Hans'

describe('i18n localization', () => {
  it('maintains complete key parity between en and zh-Hans dictionaries', () => {
    const missingInZh = Object.keys(en).filter((k) => !(k in zhHans))
    const missingInEn = Object.keys(zhHans).filter((k) => !(k in en))
    expect(missingInZh).toEqual([])
    expect(missingInEn).toEqual([])
  })

  it('substitutes Apple positional and sequential format specifiers cleanly', () => {
    expect(translate('en', 'Step %lld of %lld', 2, 5)).toBe('Step 2 of 5')
    expect(translate('zh-Hans', 'Step %lld of %lld', 2, 5)).toBe('第 2 步，共 5 步')
    expect(translate('en', '%.2f ms', 1.843)).toBe('1.84 ms')
    expect(translate('zh-Hans', '%.2f ms', 1.843)).toBe('1.84 毫秒')
    expect(translate('zh-Hans', 'Downloading the model · %lld%%', 41)).toBe('正在下载模型 · 41%')
    expect(translate('en', 'Downloading the model · %lld%%', 41)).toBe('Downloading the model · 41%')
    expect(formatTemplate('%2$@ then %1$@', ['first', 'second'])).toBe('second then first')
  })

  it('provides Windows-specific shortcut and Explorer labels in both locales', () => {
    expect(translate('en', 'Show in Explorer')).toBe('Show in Explorer')
    expect(translate('zh-Hans', 'Show in Explorer')).toBe('在资源管理器中显示')
    expect(translate('en', 'Preview')).toBe('Preview')
    expect(translate('zh-Hans', 'Preview')).toBe('预览')
    expect(translate('en', 'Settings (Ctrl+,)')).toBe('Settings (Ctrl+,)')
    expect(translate('zh-Hans', 'Settings (Ctrl+,)')).toBe('设置（Ctrl+,）')
    expect(translate('en', 'Use Ctrl, Alt or Shift with a key')).toBe('Use Ctrl, Alt or Shift with a key')
    expect(translate('zh-Hans', 'Use Ctrl, Alt or Shift with a key')).toBe('请搭配 Ctrl、Alt 或 Shift 按下一个键')
    expect(
      translate(
        'en',
        'Findex reads the folders you choose and keeps what it learns in its index, on this PC. It goes online only to download its model, once, and to check for updates (General), which sends nothing about your files.',
      ),
    ).toContain('on this PC')
    expect(
      translate(
        'zh-Hans',
        'Findex reads the folders you choose and keeps what it learns in its index, on this PC. It goes online only to download its model, once, and to check for updates (General), which sends nothing about your files.',
      ),
    ).toContain('这台电脑本地')
  })
})
