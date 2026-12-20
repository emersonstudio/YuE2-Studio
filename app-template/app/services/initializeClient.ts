import { installApiBase } from './apiBase';
import { installExternalLinkHandler } from './externalLinks';

// Imported first in index.tsx before any component runs.
installApiBase();
installExternalLinkHandler();
