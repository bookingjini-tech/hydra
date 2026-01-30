import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  async rewrites() {
    return [
      {
        source: '/api/:path*',
        destination: `${process.env.HYDRA_API_URL || 'http://localhost:3000'}/api/:path*`,
      },
      {
        source: '/health',
        destination: `${process.env.HYDRA_API_URL || 'http://localhost:3000'}/health`,
      },
    ];
  },
};

export default nextConfig;
