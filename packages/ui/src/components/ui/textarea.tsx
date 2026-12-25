import { cn } from '@ossia/viewer/lib/utils.ts';
import type { ComponentProps } from 'react';

import '@ossia/viewer/components/ui/ui.css';

export function Textarea({ className, ...props }: ComponentProps<'textarea'>) {
  return (
    <textarea
      data-slot="textarea"
      className={cn('ui-input', 'ui-textarea', className)}
      {...props}
    />
  );
}
