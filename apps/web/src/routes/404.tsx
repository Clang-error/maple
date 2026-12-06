import { NotFound } from '@/components/site';
import { seo } from '@/lib/seo';
import { createFileRoute } from '@tanstack/react-router';

/** Rendered once to `404.html`, which GitHub Pages serves for any address it has no file for. */
export const Route = createFileRoute('/404')({
	head: () => seo({ title: 'Page not found · Maple', description: 'This page does not exist.', path: '/404', hidden: true }),
	component: NotFound
});
