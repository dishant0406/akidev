import { AddLink, addMetadata } from "@/components/add-link";

export { viewport } from "@/components/add-link";
export const metadata = addMetadata;

export default async function AddPage({ searchParams }: { searchParams: Promise<{ url?: string | string[]; source?: string | string[] }> }) {
  return <AddLink kind="repository" params={await searchParams} />;
}
