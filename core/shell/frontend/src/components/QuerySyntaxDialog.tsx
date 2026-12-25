import { Code2 } from 'lucide-react'
import {
  GlassDialog,
  GlassDialogClose,
  GlassDialogContent,
  GlassDialogDescription,
  GlassDialogFooter,
  GlassDialogIcon,
  GlassDialogTitle,
} from '@/components/liquid-glass/glass-dialog'
import { useI18n } from '@/i18n'
import { glassDialogPropsFor, type ResolvedTheme } from '@/lib/theme'
import type { AppearanceStyle } from '@/lib/types'

interface QuerySyntaxDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  resolvedTheme?: ResolvedTheme
  appearance?: AppearanceStyle
  onInsertExample: (snippet: string) => void
}

const EXAMPLES: { token: string; enDesc: string; zhDesc: string }[] = [
  { token: 'type:image', enDesc: 'Filter by category (image, doc, video, audio, code, archive, font)', zhDesc: '按类型筛选（image、doc、video、audio、code、archive、font）' },
  { token: 'ext:rs,tsx', enDesc: 'Match specific file extensions (comma-separated)', zhDesc: '按扩展名筛选（逗号分隔）' },
  { token: 'kind:dir', enDesc: 'Match folders only (or kind:file for files)', zhDesc: '仅匹配文件夹（或 kind:file 仅匹配文件）' },
  { token: 'size:>10mb', enDesc: 'Filter by size (e.g. >10mb, <500kb, 1mb..20mb)', zhDesc: '按文件大小筛选（如 >10mb、<500kb、1mb..20mb）' },
  { token: 'mtime:<7d', enDesc: 'Modified window (<24h, <7d, <30d, >1y)', zhDesc: '按修改时间筛选（<24h、<7d、<30d、>1y）' },
  { token: 'git:modified', enDesc: 'Filter by Git status (modified, staged, untracked, tracked, conflict)', zhDesc: '按 Git 状态筛选（modified、staged、untracked、tracked、conflict）' },
  { token: 'sym:compute_rrf', enDesc: 'Match code symbol definitions', zhDesc: '查找代码中的符号定义' },
  { token: 're:^README\\.md$', enDesc: 'Match file names by regex (use path: for path regex)', zhDesc: '文件名正则匹配（path: 为完整路径正则）' },
  { token: '!node_modules/', enDesc: 'Exclude matching paths or terms', zhDesc: '排除特定路径或关键词' },
]

export function QuerySyntaxDialog({
  open,
  onOpenChange,
  resolvedTheme = 'light',
  appearance = 'liquid-glass',
  onInsertExample,
}: QuerySyntaxDialogProps) {
  const { lang, t } = useI18n()
  const dialogLook = glassDialogPropsFor(appearance, resolvedTheme)

  return (
    <GlassDialog open={open} onOpenChange={onOpenChange}>
      <GlassDialogContent
        tint={dialogLook.tint}
        blur={dialogLook.blur}
        optics={dialogLook.optics}
        className="!w-[min(42rem,calc(100vw-2rem))]"
      >
        <div className="flex items-start gap-3">
          <GlassDialogIcon>
            <Code2 className="size-5" />
          </GlassDialogIcon>
          <div className="min-w-0 flex-1 space-y-1">
            <GlassDialogTitle>{t('DiskIndex Query Syntax')}</GlassDialogTitle>
            <GlassDialogDescription>
              {t('Also: \'exact, ^prefix, suffix$, !exclude, re: for a name regex and path: for a path regex. Use Filters for folder paths containing spaces.')}
            </GlassDialogDescription>
          </div>
        </div>

        <div className="mt-1 max-h-[55vh] space-y-1.5 overflow-y-auto pr-1">
          {EXAMPLES.map((item) => (
            <button
              key={item.token}
              type="button"
              onClick={() => {
                onInsertExample(item.token)
                onOpenChange(false)
              }}
              className="flex w-full cursor-pointer items-center justify-between gap-3 rounded-2xl border border-black/8 bg-black/[0.03] px-3.5 py-2.5 text-left transition-colors hover:bg-black/[0.07] dark:border-white/10 dark:bg-white/[0.04] dark:hover:bg-white/[0.09]"
            >
              <code className="shrink-0 rounded-lg bg-black/8 px-2 py-0.5 font-mono text-xs font-semibold text-blue-600 dark:bg-white/10 dark:text-sky-300">
                {item.token}
              </code>
              <span className="text-xs opacity-75">
                {lang === 'zh-Hans' ? item.zhDesc : item.enDesc}
              </span>
            </button>
          ))}
        </div>

        <GlassDialogFooter>
          <GlassDialogClose variant="solid">{t('Done')}</GlassDialogClose>
        </GlassDialogFooter>
      </GlassDialogContent>
    </GlassDialog>
  )
}
