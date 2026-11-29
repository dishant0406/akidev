import { AddLink, addMetadata } from "@/components/add-link";

export { viewport } from "@/components/add-link";
export const metadata = addMetadata;

export default async function AddSourcePage({ searchParams }: { searchParams: Promise<{ url?: string | string[] }> }) {
  return <AddLink kind="source" params={await searchParams} />;
}
