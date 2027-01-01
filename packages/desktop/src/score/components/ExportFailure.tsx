import { AlertCircle } from 'lucide-react';

import { useI18n } from '../../i18n.tsx';
import { describeExportFailure } from '../utils/exportFailure.ts';

/** Keep the blocking reason visible and disclose supporting details on demand. */
export function ExportFailure({ error }: { error: unknown }) {
  const { title, message, advice, details } = describeExportFailure(error, useI18n());
  return (
    <div className="export-error export-failure" role="alert">
      <AlertCircle aria-hidden="true" size={18} />
      <div>
        <strong>{title}</strong>
        <p>{message}</p>
        {advice && <p>{advice}</p>}
        {details && (
          <details>
            <summary>{details.summary}</summary>
            <table>
              <caption>{details.caption}</caption>
              <tbody>
                {details.rows.map(({ label, value }) => (
                  <tr key={label}>
                    <th scope="row">{label}</th>
                    <td>{value}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </details>
        )}
      </div>
    </div>
  );
}
