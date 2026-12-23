target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%struct.ByteAddressBuffer = type { i32 }
%struct.RWByteAddressBuffer = type { i32 }
%"class.RWStructuredBuffer<float>" = type { float }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f16 = type { half, half, half, half, i32 }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare i32 @dx.op.atomicCompareExchange.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32) #2

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.f32(i32, %dx.types.Handle, i32, i32, float, float, float, float, i8, i32) #2

define void @run() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = alloca [8 x half], align 2
  %3 = alloca [6 x half], align 2
  %4 = alloca [6 x half], align 2
  %5 = alloca [6 x half], align 2
  %6 = alloca [6 x float], align 4
  %7 = alloca [6 x float], align 4
  %8 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %9 = alloca [6 x float], align 4
  %10 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %11 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %12 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 0, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %13 = extractvalue %dx.types.ResRet.f16 %12, 0
  %14 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 2, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %15 = extractvalue %dx.types.ResRet.f16 %14, 0
  %16 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 4, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %17 = extractvalue %dx.types.ResRet.f16 %16, 0
  %18 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 6, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %19 = extractvalue %dx.types.ResRet.f16 %18, 0
  %20 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 8, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %21 = extractvalue %dx.types.ResRet.f16 %20, 0
  %22 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 10, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %23 = extractvalue %dx.types.ResRet.f16 %22, 0
  %24 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 12, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %25 = extractvalue %dx.types.ResRet.f16 %24, 0
  %26 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 14, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %27 = extractvalue %dx.types.ResRet.f16 %26, 0
  %28 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 0
  store half %13, half* %28, align 2
  %29 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 1
  store half %15, half* %29, align 2
  %30 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 2
  store half %17, half* %30, align 2
  %31 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 3
  store half %19, half* %31, align 2
  %32 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 4
  store half %21, half* %32, align 2
  %33 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 5
  store half %23, half* %33, align 2
  %34 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 6
  store half %25, half* %34, align 2
  %35 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 7
  store half %27, half* %35, align 2
  %36 = getelementptr [6 x half], [6 x half]* %3, i32 0, i32 0
  store half 0xH0000, half* %36, align 2
  %37 = getelementptr [6 x half], [6 x half]* %3, i32 0, i32 1
  store half 0xH0000, half* %37, align 2
  %38 = getelementptr [6 x half], [6 x half]* %3, i32 0, i32 2
  store half 0xH0000, half* %38, align 2
  %39 = getelementptr [6 x half], [6 x half]* %3, i32 0, i32 3
  store half 0xH0000, half* %39, align 2
  %40 = getelementptr [6 x half], [6 x half]* %3, i32 0, i32 4
  store half 0xH0000, half* %40, align 2
  %41 = getelementptr [6 x half], [6 x half]* %3, i32 0, i32 5
  store half 0xH0000, half* %41, align 2
  br label %42

; <label>:42                                      ; preds = %64, %0
  %43 = phi i32 [ 0, %0 ], [ %65, %64 ]
  %44 = icmp slt i32 %43, 8
  br i1 %44, label %58, label %45

; <label>:45                                      ; preds = %42
  %46 = load half, half* %36, align 2
  %47 = load half, half* %37, align 2
  %48 = load half, half* %38, align 2
  %49 = load half, half* %39, align 2
  %50 = load half, half* %40, align 2
  %51 = load half, half* %41, align 2
  %52 = getelementptr [6 x half], [6 x half]* %4, i32 0, i32 0
  store half %46, half* %52, align 2
  %53 = getelementptr [6 x half], [6 x half]* %4, i32 0, i32 1
  store half %47, half* %53, align 2
  %54 = getelementptr [6 x half], [6 x half]* %4, i32 0, i32 2
  store half %48, half* %54, align 2
  %55 = getelementptr [6 x half], [6 x half]* %4, i32 0, i32 3
  store half %49, half* %55, align 2
  %56 = getelementptr [6 x half], [6 x half]* %4, i32 0, i32 4
  store half %50, half* %56, align 2
  %57 = getelementptr [6 x half], [6 x half]* %4, i32 0, i32 5
  store half %51, half* %57, align 2
  br label %78

; <label>:58                                      ; preds = %42
  %59 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 %43
  %60 = load half, half* %59, align 2
  br label %61

; <label>:61                                      ; preds = %66, %58
  %62 = phi i32 [ 0, %58 ], [ %77, %66 ]
  %63 = icmp slt i32 %62, 6
  br i1 %63, label %66, label %64

; <label>:64                                      ; preds = %61
  %65 = add i32 %43, 1
  br label %42

; <label>:66                                      ; preds = %61
  %67 = mul i32 %62, 16
  %68 = mul i32 %43, 2
  %69 = add i32 %67, %68
  %70 = add i32 128, %69
  %71 = getelementptr [6 x half], [6 x half]* %3, i32 0, i32 %62
  %72 = load half, half* %71, align 2
  %73 = call %dx.types.ResRet.f16 @dx.op.rawBufferLoad.f16(i32 139, %dx.types.Handle %1, i32 %70, i32 undef, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %74 = extractvalue %dx.types.ResRet.f16 %73, 0
  %75 = fmul fast half %74, %60
  %76 = fadd fast half %72, %75
  store half %76, half* %71, align 2
  %77 = add i32 %62, 1
  br label %61

; <label>:78                                      ; preds = %104, %45
  %79 = phi i32 [ 0, %45 ], [ %113, %104 ]
  %80 = icmp slt i32 %79, 6
  br i1 %80, label %104, label %81

; <label>:81                                      ; preds = %78
  %82 = load half, half* %52, align 2
  %83 = load half, half* %53, align 2
  %84 = load half, half* %54, align 2
  %85 = load half, half* %55, align 2
  %86 = load half, half* %56, align 2
  %87 = load half, half* %57, align 2
  %88 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 0
  store half %82, half* %88, align 2
  %89 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 1
  store half %83, half* %89, align 2
  %90 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 2
  store half %84, half* %90, align 2
  %91 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 3
  store half %85, half* %91, align 2
  %92 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 4
  store half %86, half* %92, align 2
  %93 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 5
  store half %87, half* %93, align 2
  %94 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %1, i32 16, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %95 = extractvalue %dx.types.ResRet.i32 %94, 0
  %96 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %1, i32 20, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %97 = extractvalue %dx.types.ResRet.i32 %96, 0
  %98 = getelementptr [6 x float], [6 x float]* %6, i32 0, i32 0
  store float 0.000000e+00, float* %98, align 4
  %99 = getelementptr [6 x float], [6 x float]* %6, i32 0, i32 1
  store float 0.000000e+00, float* %99, align 4
  %100 = getelementptr [6 x float], [6 x float]* %6, i32 0, i32 2
  store float 0.000000e+00, float* %100, align 4
  %101 = getelementptr [6 x float], [6 x float]* %6, i32 0, i32 3
  store float 0.000000e+00, float* %101, align 4
  %102 = getelementptr [6 x float], [6 x float]* %6, i32 0, i32 4
  store float 0.000000e+00, float* %102, align 4
  %103 = getelementptr [6 x float], [6 x float]* %6, i32 0, i32 5
  store float 0.000000e+00, float* %103, align 4
  br label %114

; <label>:104                                     ; preds = %78
  %105 = getelementptr [6 x half], [6 x half]* %4, i32 0, i32 %79
  %106 = load half, half* %105, align 2
  %107 = mul i32 %79, 4
  %108 = add i32 1024, %107
  %109 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %1, i32 %108, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %110 = extractvalue %dx.types.ResRet.f32 %109, 0
  %111 = fptrunc float %110 to half
  %112 = fadd fast half %106, %111
  store half %112, half* %105, align 2
  %113 = add i32 %79, 1
  br label %78

; <label>:114                                     ; preds = %145, %81
  %115 = phi i32 [ 0, %81 ], [ %146, %145 ]
  %116 = icmp slt i32 %115, 7
  br i1 %116, label %130, label %117

; <label>:117                                     ; preds = %114
  %118 = load float, float* %98, align 4
  %119 = load float, float* %99, align 4
  %120 = load float, float* %100, align 4
  %121 = load float, float* %101, align 4
  %122 = load float, float* %102, align 4
  %123 = load float, float* %103, align 4
  %124 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 0
  store float 0.000000e+00, float* %124, align 4
  %125 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 1
  store float 0.000000e+00, float* %125, align 4
  %126 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 2
  store float 0.000000e+00, float* %126, align 4
  %127 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 3
  store float 0.000000e+00, float* %127, align 4
  %128 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 4
  store float 0.000000e+00, float* %128, align 4
  %129 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 5
  store float 0.000000e+00, float* %129, align 4
  br label %167

; <label>:130                                     ; preds = %114
  %131 = sdiv i32 %115, 4
  %132 = icmp eq i32 %131, 0
  %133 = select i1 %132, i32 %95, i32 %97
  %134 = srem i32 %115, 4
  %135 = mul i32 8, %134
  %136 = and i32 %135, 31
  %137 = lshr i32 %133, %136
  %138 = and i32 %137, 255
  %139 = shl i32 %138, 24
  %140 = ashr i32 %139, 24
  %141 = sitofp i32 %140 to float
  br label %142

; <label>:142                                     ; preds = %147, %130
  %143 = phi i32 [ 0, %130 ], [ %166, %147 ]
  %144 = icmp slt i32 %143, 6
  br i1 %144, label %147, label %145

; <label>:145                                     ; preds = %142
  %146 = add i32 %115, 1
  br label %114

; <label>:147                                     ; preds = %142
  %148 = mul i32 %115, 8
  %149 = add i32 %148, %143
  %150 = add i32 256, %149
  %151 = getelementptr [6 x float], [6 x float]* %6, i32 0, i32 %143
  %152 = load float, float* %151, align 4
  %153 = and i32 %150, -4
  %154 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %1, i32 %153, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %155 = extractvalue %dx.types.ResRet.i32 %154, 0
  %156 = and i32 %150, 3
  %157 = mul i32 8, %156
  %158 = and i32 %157, 31
  %159 = lshr i32 %155, %158
  %160 = and i32 %159, 255
  %161 = shl i32 %160, 24
  %162 = ashr i32 %161, 24
  %163 = sitofp i32 %162 to float
  %164 = fmul fast float %163, %141
  %165 = fadd fast float %152, %164
  store float %165, float* %151, align 4
  %166 = add i32 %143, 1
  br label %142

; <label>:167                                     ; preds = %184, %117
  %168 = phi i32 [ 0, %117 ], [ %185, %184 ]
  %169 = icmp slt i32 %168, 6
  br i1 %169, label %177, label %170

; <label>:170                                     ; preds = %167
  %171 = load float, float* %124, align 4
  %172 = load float, float* %125, align 4
  %173 = load float, float* %126, align 4
  %174 = load float, float* %127, align 4
  %175 = load float, float* %128, align 4
  %176 = load float, float* %129, align 4
  br label %197

; <label>:177                                     ; preds = %167
  %178 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 %168
  %179 = load half, half* %178, align 2
  %180 = fpext half %179 to float
  br label %181

; <label>:181                                     ; preds = %186, %177
  %182 = phi i32 [ 0, %177 ], [ %196, %186 ]
  %183 = icmp slt i32 %182, 6
  br i1 %183, label %186, label %184

; <label>:184                                     ; preds = %181
  %185 = add i32 %168, 1
  br label %167

; <label>:186                                     ; preds = %181
  %187 = mul i32 %168, 24
  %188 = mul i32 %182, 4
  %189 = add i32 %187, %188
  %190 = getelementptr [6 x float], [6 x float]* %7, i32 0, i32 %182
  %191 = load float, float* %190, align 4
  %192 = call %dx.types.ResRet.f32 @dx.op.rawBufferLoad.f32(i32 139, %dx.types.Handle %8, i32 %189, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %193 = extractvalue %dx.types.ResRet.f32 %192, 0
  %194 = fmul fast float %193, %180
  %195 = fadd fast float %191, %194
  store float %195, float* %190, align 4
  %196 = add i32 %182, 1
  br label %181

; <label>:197                                     ; preds = %205, %170
  %198 = phi i32 [ 0, %170 ], [ %206, %205 ]
  %199 = icmp slt i32 %198, 6
  br i1 %199, label %201, label %200

; <label>:200                                     ; preds = %197
  br label %243

; <label>:201                                     ; preds = %197
  br label %202

; <label>:202                                     ; preds = %240, %201
  %203 = phi i32 [ 0, %201 ], [ %241, %240 ]
  %204 = icmp slt i32 %203, 8
  br i1 %204, label %207, label %205

; <label>:205                                     ; preds = %202
  %206 = add i32 %198, 1
  br label %197

; <label>:207                                     ; preds = %202
  %208 = mul i32 %198, 16
  %209 = mul i32 %203, 2
  %210 = add i32 %208, %209
  %211 = add i32 256, %210
  %212 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 %198
  %213 = load half, half* %212, align 2
  %214 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 %203
  %215 = load half, half* %214, align 2
  %216 = fmul fast half %213, %215
  %217 = and i32 %211, -4
  %218 = and i32 %211, 3
  %219 = mul i32 8, %218
  %220 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %8, i32 %217, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %221 = extractvalue %dx.types.ResRet.i32 %220, 0
  br label %222

; <label>:222                                     ; preds = %242, %207
  %223 = phi i32 [ %221, %207 ], [ %238, %242 ]
  %224 = and i32 %219, 31
  %225 = shl i32 65535, %224
  %226 = xor i32 %225, -1
  %227 = and i32 %223, %226
  %228 = lshr i32 %223, %224
  %229 = and i32 %228, 65535
  %230 = trunc i32 %229 to i16
  %231 = bitcast i16 %230 to half
  %232 = fadd fast half %231, %216
  %233 = bitcast half %232 to i16
  %234 = zext i16 %233 to i32
  %235 = and i32 %234, 65535
  %236 = shl i32 %235, %224
  %237 = or i32 %227, %236
  %238 = call i32 @dx.op.atomicCompareExchange.i32(i32 79, %dx.types.Handle %8, i32 %217, i32 undef, i32 undef, i32 %223, i32 %237)  ; AtomicCompareExchange(handle,offset0,offset1,offset2,compareValue,newValue)
  %239 = icmp eq i32 %238, %223
  br i1 %239, label %240, label %242

; <label>:240                                     ; preds = %222
  %241 = add i32 %203, 1
  br label %202

; <label>:242                                     ; preds = %222
  br label %222

; <label>:243                                     ; preds = %251, %200
  %244 = phi i32 [ 0, %200 ], [ %252, %251 ]
  %245 = icmp slt i32 %244, 6
  br i1 %245, label %247, label %246

; <label>:246                                     ; preds = %243
  br label %289

; <label>:247                                     ; preds = %243
  br label %248

; <label>:248                                     ; preds = %286, %247
  %249 = phi i32 [ 0, %247 ], [ %287, %286 ]
  %250 = icmp slt i32 %249, 8
  br i1 %250, label %253, label %251

; <label>:251                                     ; preds = %248
  %252 = add i32 %244, 1
  br label %243

; <label>:253                                     ; preds = %248
  %254 = mul i32 %244, 16
  %255 = mul i32 %249, 2
  %256 = add i32 %254, %255
  %257 = add i32 512, %256
  %258 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 %244
  %259 = load half, half* %258, align 2
  %260 = getelementptr [8 x half], [8 x half]* %2, i32 0, i32 %249
  %261 = load half, half* %260, align 2
  %262 = fmul fast half %259, %261
  %263 = and i32 %257, -4
  %264 = and i32 %257, 3
  %265 = mul i32 8, %264
  %266 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %8, i32 %263, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %267 = extractvalue %dx.types.ResRet.i32 %266, 0
  br label %268

; <label>:268                                     ; preds = %288, %253
  %269 = phi i32 [ %267, %253 ], [ %284, %288 ]
  %270 = and i32 %265, 31
  %271 = shl i32 65535, %270
  %272 = xor i32 %271, -1
  %273 = and i32 %269, %272
  %274 = lshr i32 %269, %270
  %275 = and i32 %274, 65535
  %276 = trunc i32 %275 to i16
  %277 = bitcast i16 %276 to half
  %278 = fadd fast half %277, %262
  %279 = bitcast half %278 to i16
  %280 = zext i16 %279 to i32
  %281 = and i32 %280, 65535
  %282 = shl i32 %281, %270
  %283 = or i32 %273, %282
  %284 = call i32 @dx.op.atomicCompareExchange.i32(i32 79, %dx.types.Handle %8, i32 %263, i32 undef, i32 undef, i32 %269, i32 %283)  ; AtomicCompareExchange(handle,offset0,offset1,offset2,compareValue,newValue)
  %285 = icmp eq i32 %284, %269
  br i1 %285, label %286, label %288

; <label>:286                                     ; preds = %268
  %287 = add i32 %249, 1
  br label %248

; <label>:288                                     ; preds = %268
  br label %268

; <label>:289                                     ; preds = %336, %246
  %290 = phi i32 [ 0, %246 ], [ %337, %336 ]
  %291 = icmp slt i32 %290, 6
  br i1 %291, label %308, label %292

; <label>:292                                     ; preds = %289
  %293 = fadd fast float %118, %171
  %294 = fadd fast float %119, %172
  %295 = fadd fast float %120, %173
  %296 = fadd fast float %121, %174
  %297 = fadd fast float %122, %175
  %298 = fadd fast float %123, %176
  %299 = getelementptr [6 x float], [6 x float]* %9, i32 0, i32 0
  store float %293, float* %299, align 4
  %300 = getelementptr [6 x float], [6 x float]* %9, i32 0, i32 1
  store float %294, float* %300, align 4
  %301 = getelementptr [6 x float], [6 x float]* %9, i32 0, i32 2
  store float %295, float* %301, align 4
  %302 = getelementptr [6 x float], [6 x float]* %9, i32 0, i32 3
  store float %296, float* %302, align 4
  %303 = getelementptr [6 x float], [6 x float]* %9, i32 0, i32 4
  store float %297, float* %303, align 4
  %304 = getelementptr [6 x float], [6 x float]* %9, i32 0, i32 5
  store float %298, float* %304, align 4
  %305 = getelementptr [6 x float], [6 x float]* %9, i32 0, i32 %11
  %306 = load float, float* %305, align 4
  %307 = fadd fast float %306, %298
  call void @dx.op.rawBufferStore.f32(i32 140, %dx.types.Handle %10, i32 %11, i32 0, float %307, float undef, float undef, float undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  ret void

; <label>:308                                     ; preds = %289
  %309 = mul i32 %290, 2
  %310 = add i32 1024, %309
  %311 = getelementptr [6 x half], [6 x half]* %5, i32 0, i32 %290
  %312 = load half, half* %311, align 2
  %313 = and i32 %310, -4
  %314 = and i32 %310, 3
  %315 = mul i32 8, %314
  %316 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %8, i32 %313, i32 undef, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %317 = extractvalue %dx.types.ResRet.i32 %316, 0
  br label %318

; <label>:318                                     ; preds = %338, %308
  %319 = phi i32 [ %317, %308 ], [ %334, %338 ]
  %320 = and i32 %315, 31
  %321 = shl i32 65535, %320
  %322 = xor i32 %321, -1
  %323 = and i32 %319, %322
  %324 = lshr i32 %319, %320
  %325 = and i32 %324, 65535
  %326 = trunc i32 %325 to i16
  %327 = bitcast i16 %326 to half
  %328 = fadd fast half %327, %312
  %329 = bitcast half %328 to i16
  %330 = zext i16 %329 to i32
  %331 = and i32 %330, 65535
  %332 = shl i32 %331, %320
  %333 = or i32 %323, %332
  %334 = call i32 @dx.op.atomicCompareExchange.i32(i32 79, %dx.types.Handle %8, i32 %313, i32 undef, i32 undef, i32 %319, i32 %333)  ; AtomicCompareExchange(handle,offset0,offset1,offset2,compareValue,newValue)
  %335 = icmp eq i32 %334, %319
  br i1 %335, label %336, label %338

; <label>:336                                     ; preds = %318
  %337 = add i32 %290, 1
  br label %289

; <label>:338                                     ; preds = %318
  br label %318
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!11}

!0 = !{!"slag"}
!1 = !{i32 1, i32 2}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 2}
!4 = !{!5, !7, null, null}
!5 = !{!6}
!6 = !{i32 0, %struct.ByteAddressBuffer* undef, !"weights", i32 0, i32 0, i32 1, i32 11, i32 0, null}
!7 = !{!8, !9}
!8 = !{i32 0, %struct.RWByteAddressBuffer* undef, !"gradients", i32 0, i32 0, i32 1, i32 11, i1 false, i1 false, i1 false, null}
!9 = !{i32 1, %"class.RWStructuredBuffer<float>"* undef, !"results", i32 0, i32 1, i32 1, i32 12, i1 false, i1 false, i1 false, !10}
!10 = !{i32 1, i32 4}
!11 = !{void ()* @run, !"run", null, !4, !12}
!12 = !{i32 0, i64 8388656, i32 4, !13}
!13 = !{i32 4, i32 1, i32 1}
