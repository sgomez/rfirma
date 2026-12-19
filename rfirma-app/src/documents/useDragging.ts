//! Qué abriría lo que se arrastra encima de la ventana mientras dura el arrastre.

import { useEffect, useState } from "react";
import type { DocumentDrops, Dragging } from "./drops";

export function useDragging(drops: DocumentDrops): Dragging | null {
  const [dragging, setDragging] = useState<Dragging | null>(null);
  useEffect(() => drops.subscribeDragging(setDragging), [drops]);
  return dragging;
}
