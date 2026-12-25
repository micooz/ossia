import * as TooltipPrimitive from '@radix-ui/react-tooltip';
import { type ComponentProps, createContext, useContext, useState } from 'react';

import { cn } from '../../lib/utils.ts';

import './ui.css';

function TooltipProvider({
  delayDuration = 0,
  ...props
}: ComponentProps<typeof TooltipPrimitive.Provider>) {
  return <TooltipPrimitive.Provider delayDuration={delayDuration} {...props} />;
}

function Tooltip(props: ComponentProps<typeof TooltipPrimitive.Root>) {
  return <TooltipPrimitive.Root {...props} />;
}

function TooltipTrigger(props: ComponentProps<typeof TooltipPrimitive.Trigger>) {
  return <TooltipPrimitive.Trigger data-slot="tooltip-trigger" {...props} />;
}

function TooltipContent({
  className,
  container,
  sideOffset = 4,
  children,
  ...props
}: ComponentProps<typeof TooltipPrimitive.Content> & {
  /** Keep the portal in the top layer when its trigger is inside a modal dialog. */
  container?: ComponentProps<typeof TooltipPrimitive.Portal>['container'];
}) {
  return (
    <TooltipPrimitive.Portal container={container}>
      <TooltipPrimitive.Content
        data-slot="tooltip-content"
        className={cn('ui-tooltip-content', className)}
        sideOffset={sideOffset}
        {...props}
      >
        {children}
        <TooltipPrimitive.Arrow className="ui-tooltip-arrow" />
      </TooltipPrimitive.Content>
    </TooltipPrimitive.Portal>
  );
}

const TooltipHintsDisabled = createContext(false);

/** A short text hint anchored to a single control, including a menu or popover trigger. */
function TooltipHint({
  label,
  side = 'top',
  suppressed,
  contentClassName,
  children,
  ...trigger
}: ComponentProps<typeof TooltipTrigger> & {
  label: string | undefined;
  side?: ComponentProps<typeof TooltipContent>['side'];
  suppressed?: boolean;
  contentClassName?: string;
}) {
  const disabled = useContext(TooltipHintsDisabled) || suppressed || !label;
  const [open, setOpen] = useState(false);
  // A shortcut can open a panel without moving the pointer off the trigger.
  if (open && disabled) setOpen(false);
  return (
    <Tooltip
      disableHoverableContent
      open={open}
      onOpenChange={(next) =>
        setOpen(next && !disabled && !matchMedia('(hover: none), (pointer: coarse)').matches)
      }
    >
      <TooltipTrigger asChild data-tooltip={label} {...trigger}>
        {children}
      </TooltipTrigger>
      {label && (
        <TooltipContent
          className={cn('ui-tooltip-hint', contentClassName)}
          side={side}
          collisionPadding={8}
        >
          {label}
        </TooltipContent>
      )}
    </Tooltip>
  );
}

export {
  Tooltip,
  TooltipContent,
  TooltipHint,
  TooltipHintsDisabled,
  TooltipProvider,
  TooltipTrigger,
};
