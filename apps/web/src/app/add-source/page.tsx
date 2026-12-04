import { AddLink, addMetadataFor } from "@/components/add-link";

export { viewport } from "@/components/add-link";

type Params = { url?: string | string[] };

export async function generateMetadata({ searchParams }: { searchParams: Promise<Params> }) {
  return addMetadataFor("/add-source", await searchParams);
}

export default async function AddSourcePage({ searchParams }: { searchParams: Promise<Params> }) {
  return <AddLink kind="source" params={await searchParams} />;
}
