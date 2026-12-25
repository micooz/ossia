import '../polyfills.ts';
import { configureDiagnostics } from '@ossia/viewer/utils/diagnostics.ts';
import { createRoot } from 'react-dom/client';

import { matchSystemLanguage } from '../i18n.tsx';
import { ScorePage } from './ScorePage.tsx';
import { reportBrowserFailure } from './utils/diagnostics.ts';
import { documentIdFromLocation } from './utils/endpoint.ts';

import 'dialog-polyfill/dist/dialog-polyfill.css';
import './score.css';
import '../components/dialog-scrollbar.css';
import '../legacy-webkit.css';

configureDiagnostics(reportBrowserFailure, documentIdFromLocation);

const element = document.getElementById('root');
if (!element) throw new Error('missing #root');
const root = createRoot(element);
const fallbackLanguage = matchSystemLanguage(navigator.languages);
document.documentElement.lang = fallbackLanguage;
root.render(<ScorePage fallbackLanguage={fallbackLanguage} />);
