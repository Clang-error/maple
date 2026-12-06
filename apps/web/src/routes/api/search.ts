import { source } from '@/lib/source';
import { createFileRoute } from '@tanstack/react-router';
import { createFromSource } from 'fumadocs-core/search/server';

const server = createFromSource(source, { language: 'english' });

/** The whole search index, which the browser searches itself, so it works as one static file. */
export const Route = createFileRoute('/api/search')({
	server: { handlers: { GET: () => server.staticGET() } }
});
