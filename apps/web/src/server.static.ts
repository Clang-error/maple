import handler, { createServerEntry } from '@tanstack/react-start/server-entry';

// The static build has no Worker: the pages and API routes are rendered once and saved as files.
export default createServerEntry({ fetch: (request, opts) => handler.fetch(request, opts) });
