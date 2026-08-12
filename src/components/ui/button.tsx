import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes } from "react";

import { cn } from "../../lib/utils";

const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 rounded-xl text-sm font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-moss/40 disabled:pointer-events-none disabled:opacity-45",
  {
    variants: {
      variant: {
        default: "bg-moss px-4 py-2.5 text-white hover:bg-moss/90",
        secondary: "bg-sand px-4 py-2.5 text-ink hover:bg-[#ddd2c2]",
        ghost: "px-3 py-2 text-stone-600 hover:bg-stone-100 hover:text-ink",
        outline: "border border-stone-300 bg-white px-4 py-2.5 text-ink hover:bg-stone-50",
        quiet: "px-2 py-1.5 text-stone-500 hover:bg-stone-100 hover:text-ink",
      },
      size: {
        default: "",
        sm: "text-xs",
        icon: "h-9 w-9 p-0",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  },
);

export interface ButtonProps
  extends ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof buttonVariants> {}

export function Button({ className, variant, size, ...props }: ButtonProps) {
  return <button className={cn(buttonVariants({ variant, size }), className)} {...props} />;
}
