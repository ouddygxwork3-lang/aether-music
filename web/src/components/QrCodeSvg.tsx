import React, { useMemo } from 'react';
import QRCode from 'qrcode';

interface QrCodeSvgProps {
  value: string;
  size?: number;
  className?: string;
}

/**
 * 100% locally computed SVG QR Code (zero external QR API requests).
 */
export const QrCodeSvg: React.FC<QrCodeSvgProps> = ({ value, size = 212, className = '' }) => {
  const matrix = useMemo(() => {
    try {
      const qr = QRCode.create(value || 'http://127.0.0.1:8787/api/apk/download', {
        errorCorrectionLevel: 'M',
      });
      const dim = qr.modules.size;
      const cells: Array<{ x: number; y: number }> = [];
      for (let y = 0; y < dim; y++) {
        for (let x = 0; x < dim; x++) {
          if (qr.modules.get(x, y)) {
            cells.push({ x, y });
          }
        }
      }
      return { dim, cells };
    } catch {
      return { dim: 21, cells: [] };
    }
  }, [value]);

  const quietZone = 3;
  const viewDim = matrix.dim + quietZone * 2;

  return (
    <div
      className={`inline-flex items-center justify-center rounded-[24px] bg-white p-3.5 shadow-xl ${className}`}
      style={{ width: size, height: size }}
    >
      <svg
        viewBox={`0 0 ${viewDim} ${viewDim}`}
        width="100%"
        height="100%"
        role="img"
        aria-label={`QR code for ${value}`}
      >
        <rect width={viewDim} height={viewDim} fill="#FFFFFF" rx="1.5" />
        <g fill="#0A0A0E">
          {matrix.cells.map((c) => (
            <rect
              key={`${c.x}-${c.y}`}
              x={c.x + quietZone}
              y={c.y + quietZone}
              width={0.92}
              height={0.92}
              rx={0.22}
            />
          ))}
        </g>
      </svg>
    </div>
  );
};
