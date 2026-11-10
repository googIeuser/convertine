import { useVirtualizer } from '@tanstack/react-virtual';
import { useRef, type ReactNode } from 'react';

export default function VirtualList<T>({
  items,
  row,
  height = 64,
}: {
  items: T[];
  row: (item: T, index: number) => ReactNode;
  height?: number;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const virtual = useVirtualizer({
    count: items.length,
    getScrollElement: () => ref.current,
    estimateSize: () => height,
    overscan: 8,
  });
  return (
    <div ref={ref} className="virtual-list">
      <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
        {virtual.getVirtualItems().map((v) => (
          <div
            key={v.key}
            className="virtual-row"
            data-index={v.index}
            ref={virtual.measureElement}
            style={{ minHeight: height, transform: `translateY(${v.start}px)` }}
          >
            {row(items[v.index], v.index)}
          </div>
        ))}
      </div>
    </div>
  );
}
