import { isWindowsHost } from './tauri'

const UNWALKED = new Set([
  'node_modules',
  'bower_components',
  'venv',
  'site-packages',
  '__pycache__',
  'DerivedData',
  'Pods',
  'Carthage',
])

export function canonPath(p: string): string {
  return (p || '').replaceAll('\\', '/').replace(/(.)\/+$/, '$1')
}

export function pathKey(p: string): string {
  return isWindowsHost() ? canonPath(p).toLowerCase() : canonPath(p)
}

export function samePath(a: string, b: string): boolean {
  return pathKey(a) === pathKey(b)
}

export function isInsidePath(path: string, folder: string): boolean {
  return pathKey(path).startsWith(`${pathKey(folder)}/`)
}

export function parentOfPath(path: string): string {
  const c = canonPath(path)
  const idx = c.lastIndexOf('/')
  return idx > 0 ? c.slice(0, idx) : c
}

export function pathReaches(path: string, folder: string): boolean {
  if (!isInsidePath(path, folder)) return false
  return !canonPath(path)
    .slice(canonPath(folder).length + 1)
    .split('/')
    .some((part) => part.startsWith('.') || part.endsWith('.noindex') || UNWALKED.has(part))
}

export function uniquePaths(paths: string[]): string[] {
  return paths.filter((p, idx) => paths.findIndex((o) => samePath(o, p)) === idx)
}

export function isPathSearched(path: string, chosen: string[], skipped: string[]): boolean {
  return chosen.some(
    (folder) =>
      (samePath(path, folder) || pathReaches(path, folder)) &&
      !skipped.some(
        (skip) => isInsidePath(skip, folder) && (samePath(path, skip) || isInsidePath(path, skip)),
      ),
  )
}

export function computeFinalFolders(chosen: string[], skipped: string[]): {
  finalFolders: string[]
  finalSkips: string[]
} {
  const all = uniquePaths(chosen)
  const finalFolders = all.filter(
    (folder) =>
      !all.some(
        (other) =>
          !samePath(other, folder) &&
          pathReaches(folder, other) &&
          !skipped.some(
            (skip) => isInsidePath(skip, other) && (samePath(folder, skip) || isInsidePath(folder, skip)),
          ),
      ),
  )
  const finalSkips = uniquePaths(skipped).filter((skip) =>
    finalFolders.some((f) => isInsidePath(skip, f)),
  )
  return { finalFolders, finalSkips }
}

export function formatDurationSeconds(sec: number): string {
  if (sec < 1) return '< 1 s'
  if (sec < 60) return `${Math.round(sec)} s`
  if (sec < 3600) return `${Math.round(sec / 60)} min`
  return `${(sec / 3600).toFixed(1)} h`
}
