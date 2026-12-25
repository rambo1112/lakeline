// Bake a seamless single-channel wetness map. No runtime C++ dependencies.
#include <cmath>
#include <fstream>
#include <random>
#include <algorithm>
int main() {
    std::mt19937 rng(1307);
    float noise[128][128]{};
    for (int n=4; n<=128; n*=2) {
        float grid[128][128];
        for(int i=0;i<n;i++) for(int j=0;j<n;j++)
            grid[i][j]=float(rng()%10000)/10000-.5f;
        for(int i=0;i<128;i++) for(int j=0;j<128;j++){
            float x=i*n/128.f, y=j*n/128.f;
            int a=int(x), b=int(y), c=(a+1)%n,d=(b+1)%n;
            x-=a; y-=b;
            noise[i][j]+= ( (grid[a][b]*(1-y)+grid[a][d]*y)*(1-x)
                          + (grid[c][b]*(1-y)+grid[c][d]*y)*x ) / std::sqrt(float(n));
        }
    }
    std::ofstream out("client/src/asphalt.bin",std::ios::binary);
    for(auto &row:noise) for(float v:row)
        out.put(char(std::clamp(115+int(v*580),0,255)));
    return out.good()?0:1;
}
