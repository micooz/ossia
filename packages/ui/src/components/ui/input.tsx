import { cn } from '@ossia/viewer/lib/utils.ts';
import type { ComponentProps } from 'react';

import '@ossia/viewer/components/ui/ui.css';

export function Input({ className, type, ...props }: ComponentProps<'input'>) {
  return <input type={type} data-slot="input" className={cn('ui-input', className)} {...props} />;
}
