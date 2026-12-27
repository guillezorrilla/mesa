import { useRef, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
export function SketchDialog({
  close,
  add,
}: {
  close: () => void;
  add: (files: File[]) => Promise<boolean>;
}) {
  const pad = useRef<HTMLCanvasElement>(null);
  const [empty, setEmpty] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, fail] = useState('');
  return (
    <ActionDialog
      title="Sketch"
      description="Draw with your mouse, trackpad or pen. The image will be attached to your draft."
      testId="sketch"
      size="medium"
      dirty={!empty}
      submit={{ label: 'Attach sketch', disabled: empty || busy, testId: 'attach-sketch' }}
      onCancel={close}
      error={error}
      aside={
        <Button
          type="button"
          variant="ghost"
          onClick={() => {
            pad.current?.getContext('2d')?.clearRect(0, 0, 1200, 720);
            setEmpty(true);
          }}
        >
          Clear
        </Button>
      }
      onSubmit={() => {
        const canvas = pad.current;
        if (!canvas || empty || busy) return;
        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        ctx.globalCompositeOperation = 'destination-over';
        ctx.fillStyle = 'white';
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.globalCompositeOperation = 'source-over';
        setBusy(true);
        canvas.toBlob(async (blob) => {
          if (!blob) {
            setBusy(false);
            fail('Could not read this sketch.');
            return;
          }
          const staged = await add([new File([blob], 'Sketch.png', { type: blob.type })]);
          setBusy(false);
          if (staged) close();
          else fail('Could not attach the sketch. Try again.');
        });
      }}
    >
      <canvas
        ref={pad}
        aria-label="Sketch pad"
        className="w-full touch-none cursor-crosshair rounded-lg border bg-white"
        width={1200}
        height={720}
        onPointerDown={(e) => {
          const el = e.currentTarget;
          el.setPointerCapture(e.pointerId);
          const ctx = el.getContext('2d');
          if (!ctx) return;
          ctx.lineCap = 'round';
          ctx.lineWidth = 5;
          ctx.beginPath();
          ctx.moveTo(
            (e.nativeEvent.offsetX * el.width) / el.clientWidth,
            (e.nativeEvent.offsetY * el.height) / el.clientHeight,
          );
        }}
        onPointerMove={(e) => {
          const el = e.currentTarget;
          if (!el.hasPointerCapture(e.pointerId)) return;
          const ctx = el.getContext('2d');
          if (!ctx) return;
          ctx.lineTo(
            (e.nativeEvent.offsetX * el.width) / el.clientWidth,
            (e.nativeEvent.offsetY * el.height) / el.clientHeight,
          );
          ctx.stroke();
          setEmpty(false);
        }}
      />
    </ActionDialog>
  );
}
