import {
  Camera,
  Code2,
  File,
  FileText,
  Film,
  Folder,
  Image as ImageIcon,
  Music,
} from 'lucide-react'
import type { MatchSource, ResultKind } from '@/lib/types'

export function ResultIcon({
  kind,
  className = 'size-5',
}: {
  kind: ResultKind
  className?: string
}) {
  switch (kind) {
    case 'screenshots':
      return <Camera className={className} />
    case 'images':
      return <ImageIcon className={className} />
    case 'documents':
      return <FileText className={className} />
    case 'video':
      return <Film className={className} />
    case 'audio':
      return <Music className={className} />
    case 'code':
      return <Code2 className={className} />
    case 'folders':
      return <Folder className={className} />
    default:
      return <File className={className} />
  }
}

export function sourceLabelKey(source: MatchSource): string {
  switch (source) {
    case 'meaning':
      return 'Meaning'
    case 'name':
      return 'Name'
    case 'content':
      return 'Content'
    case 'symbol':
      return 'Symbol'
    case 'recent':
      return 'Recent'
  }
}
