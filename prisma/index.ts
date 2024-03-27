import { PrismaClient } from '@prisma/client'

const prisma = new PrismaClient()

async function main() {
  let cursor_id: number = 1;
  while (true) {
    const xs = await prisma.fuelBlock.findMany({
      include: {
        Transactions: {
          include: {
            Transaction: {
              include: {
                Mint: {
                  include: {
                    tx_pointer: true,
                    input_contract: true,
                    output_contract: true,
                    mint_asset: true,
                  },
                },
                Create: true,
                Script: true,
              },
            }
          },
        },
        header: true,
      },
      orderBy: {
        id: 'asc'
      },
      cursor: {
        id: cursor_id
      }
    });
    for (let i = 0; i < xs.length; i++) {
      if (xs[i].id <= cursor_id) {
        continue;
      }
      console.log(`Block#${xs[i].height}`);
      console.log("Header");
      console.log(xs[i].header);
      console.log("Transactions");
      console.dir(xs[i].Transactions.map((t) => t.Transaction), { depth: 2 });
      console.log("\n");
      cursor_id = xs[i].id;
    }
    await sleep(200)
  }
}

function sleep(ms: number) {
  return new Promise(resolve => setTimeout(resolve, ms));
}

main()
  .then(async () => {
    await prisma.$disconnect()
  })
  .catch(async (e) => {
    console.error(e)
    await prisma.$disconnect()
    process.exit(1)
  })
