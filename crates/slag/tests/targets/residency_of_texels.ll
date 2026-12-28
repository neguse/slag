target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWTexture1D<float>" = type { float }
%"class.RWTexture2D<vector<float, 4> >" = type { <4 x float> }
%"class.RWTexture2DArray<vector<unsigned int, 2> >" = type { <2 x i32> }
%"class.RWTexture3D<vector<int, 4> >" = type { <4 x i32> }
%"class.RasterizerOrderedTexture2D<vector<float, 4> >" = type { <4 x float> }
%"class.Buffer<vector<float, 4> >" = type { <4 x float> }
%"class.RWBuffer<unsigned int>" = type { i32 }
%"class.RasterizerOrderedBuffer<vector<int, 4> >" = type { <4 x i32> }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.f32 = type { float, float, float, float, i32 }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #1

; Function Attrs: nounwind readonly
declare i1 @dx.op.checkAccessFullyMapped.i32(i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.textureLoad.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32, %dx.types.Handle, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

define void @shade() {
  %1 = alloca [9 x i32], align 4
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 1, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 2, i32 3, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 3, i32 4, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %6 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 4, i32 5, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %7 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %8 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 5, i32 6, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %9 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 6, i32 7, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %12 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %13 = fptosi float %10 to i32
  %14 = fptosi float %11 to i32
  %15 = fptosi float %12 to i32
  %16 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %2, i32 undef, i32 %13, i32 undef, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %17 = extractvalue %dx.types.ResRet.f32 %16, 0
  %18 = extractvalue %dx.types.ResRet.f32 %16, 4
  %19 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %18)  ; CheckAccessFullyMapped(status)
  %20 = and i1 true, %19
  %21 = zext i1 %20 to i32
  %22 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 0
  store i32 %21, i32* %22, align 4
  %23 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %3, i32 undef, i32 %13, i32 %14, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %24 = extractvalue %dx.types.ResRet.f32 %23, 0
  %25 = extractvalue %dx.types.ResRet.f32 %23, 1
  %26 = extractvalue %dx.types.ResRet.f32 %23, 2
  %27 = extractvalue %dx.types.ResRet.f32 %23, 3
  %28 = extractvalue %dx.types.ResRet.f32 %23, 4
  %29 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %28)  ; CheckAccessFullyMapped(status)
  %30 = and i1 true, %29
  %31 = zext i1 %30 to i32
  %32 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 1
  store i32 %31, i32* %32, align 4
  %33 = fadd fast float %17, %24
  %34 = fadd fast float %17, %25
  %35 = fadd fast float %17, %26
  %36 = fadd fast float %17, %27
  %37 = call %dx.types.ResRet.i32 @dx.op.textureLoad.i32(i32 66, %dx.types.Handle %4, i32 undef, i32 %13, i32 %14, i32 %15, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %38 = extractvalue %dx.types.ResRet.i32 %37, 0
  %39 = extractvalue %dx.types.ResRet.i32 %37, 1
  %40 = extractvalue %dx.types.ResRet.i32 %37, 4
  %41 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %40)  ; CheckAccessFullyMapped(status)
  %42 = and i1 true, %41
  %43 = zext i1 %42 to i32
  %44 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 2
  store i32 %43, i32* %44, align 4
  %45 = uitofp i32 %38 to float
  %46 = uitofp i32 %39 to float
  %47 = fadd fast float %33, %45
  %48 = fadd fast float %34, %46
  %49 = call %dx.types.ResRet.i32 @dx.op.textureLoad.i32(i32 66, %dx.types.Handle %5, i32 undef, i32 %13, i32 %14, i32 %15, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %50 = extractvalue %dx.types.ResRet.i32 %49, 0
  %51 = extractvalue %dx.types.ResRet.i32 %49, 1
  %52 = extractvalue %dx.types.ResRet.i32 %49, 2
  %53 = extractvalue %dx.types.ResRet.i32 %49, 3
  %54 = extractvalue %dx.types.ResRet.i32 %49, 4
  %55 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %54)  ; CheckAccessFullyMapped(status)
  %56 = and i1 true, %55
  %57 = zext i1 %56 to i32
  %58 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 3
  store i32 %57, i32* %58, align 4
  %59 = sitofp i32 %50 to float
  %60 = sitofp i32 %51 to float
  %61 = sitofp i32 %52 to float
  %62 = sitofp i32 %53 to float
  %63 = fadd fast float %47, %59
  %64 = fadd fast float %48, %60
  %65 = fadd fast float %35, %61
  %66 = fadd fast float %36, %62
  %67 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %6, i32 undef, i32 %13, i32 %14, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %68 = extractvalue %dx.types.ResRet.f32 %67, 0
  %69 = extractvalue %dx.types.ResRet.f32 %67, 1
  %70 = extractvalue %dx.types.ResRet.f32 %67, 2
  %71 = extractvalue %dx.types.ResRet.f32 %67, 3
  %72 = extractvalue %dx.types.ResRet.f32 %67, 4
  %73 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %72)  ; CheckAccessFullyMapped(status)
  %74 = and i1 true, %73
  %75 = zext i1 %74 to i32
  %76 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 4
  store i32 %75, i32* %76, align 4
  %77 = fadd fast float %63, %68
  %78 = fadd fast float %64, %69
  %79 = fadd fast float %65, %70
  %80 = fadd fast float %66, %71
  %81 = call %dx.types.ResRet.f32 @dx.op.bufferLoad.f32(i32 68, %dx.types.Handle %7, i32 %13, i32 undef)  ; BufferLoad(srv,index,wot)
  %82 = extractvalue %dx.types.ResRet.f32 %81, 0
  %83 = extractvalue %dx.types.ResRet.f32 %81, 1
  %84 = extractvalue %dx.types.ResRet.f32 %81, 2
  %85 = extractvalue %dx.types.ResRet.f32 %81, 3
  %86 = extractvalue %dx.types.ResRet.f32 %81, 4
  %87 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %86)  ; CheckAccessFullyMapped(status)
  %88 = and i1 true, %87
  %89 = zext i1 %88 to i32
  %90 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 5
  store i32 %89, i32* %90, align 4
  %91 = fadd fast float %77, %82
  %92 = fadd fast float %78, %83
  %93 = fadd fast float %79, %84
  %94 = fadd fast float %80, %85
  %95 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %8, i32 %13, i32 undef)  ; BufferLoad(srv,index,wot)
  %96 = extractvalue %dx.types.ResRet.i32 %95, 0
  %97 = extractvalue %dx.types.ResRet.i32 %95, 4
  %98 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %97)  ; CheckAccessFullyMapped(status)
  %99 = and i1 true, %98
  %100 = zext i1 %99 to i32
  %101 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 6
  store i32 %100, i32* %101, align 4
  %102 = uitofp i32 %96 to float
  %103 = fadd fast float %91, %102
  %104 = fadd fast float %92, %102
  %105 = fadd fast float %93, %102
  %106 = fadd fast float %94, %102
  %107 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %9, i32 %13, i32 undef)  ; BufferLoad(srv,index,wot)
  %108 = extractvalue %dx.types.ResRet.i32 %107, 0
  %109 = extractvalue %dx.types.ResRet.i32 %107, 1
  %110 = extractvalue %dx.types.ResRet.i32 %107, 2
  %111 = extractvalue %dx.types.ResRet.i32 %107, 3
  %112 = extractvalue %dx.types.ResRet.i32 %107, 4
  %113 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %112)  ; CheckAccessFullyMapped(status)
  %114 = and i1 true, %113
  %115 = zext i1 %114 to i32
  %116 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 7
  store i32 %115, i32* %116, align 4
  %117 = sitofp i32 %108 to float
  %118 = sitofp i32 %109 to float
  %119 = sitofp i32 %110 to float
  %120 = sitofp i32 %111 to float
  %121 = fadd fast float %103, %117
  %122 = fadd fast float %104, %118
  %123 = fadd fast float %105, %119
  %124 = fadd fast float %106, %120
  %125 = add i32 %13, %14
  %126 = add i32 %14, %13
  %127 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %3, i32 undef, i32 %125, i32 %126, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %128 = extractvalue %dx.types.ResRet.f32 %127, 0
  %129 = extractvalue %dx.types.ResRet.f32 %127, 1
  %130 = extractvalue %dx.types.ResRet.f32 %127, 2
  %131 = extractvalue %dx.types.ResRet.f32 %127, 3
  %132 = extractvalue %dx.types.ResRet.f32 %127, 4
  %133 = call i1 @dx.op.checkAccessFullyMapped.i32(i32 71, i32 %132)  ; CheckAccessFullyMapped(status)
  %134 = and i1 true, %133
  %135 = zext i1 %134 to i32
  %136 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 8
  store i32 %135, i32* %136, align 4
  %137 = fadd fast float %121, %128
  %138 = fadd fast float %122, %129
  %139 = fadd fast float %123, %130
  %140 = fadd fast float %124, %131
  br label %141

; <label>:141                                     ; preds = %151, %0
  %142 = phi i1 [ true, %0 ], [ %152, %151 ]
  %143 = phi i32 [ 0, %0 ], [ %153, %151 ]
  %144 = icmp slt i32 %143, 9
  br i1 %144, label %146, label %145

; <label>:145                                     ; preds = %141
  br i1 %142, label %160, label %154

; <label>:146                                     ; preds = %141
  br i1 %142, label %147, label %151

; <label>:147                                     ; preds = %146
  %148 = getelementptr [9 x i32], [9 x i32]* %1, i32 0, i32 %143
  %149 = load i32, i32* %148, align 4
  %150 = icmp ne i32 %149, 0
  br label %151

; <label>:151                                     ; preds = %147, %146
  %152 = phi i1 [ false, %146 ], [ %150, %147 ]
  %153 = add i32 %143, 1
  br label %141

; <label>:154                                     ; preds = %145
  %155 = call %dx.types.ResRet.f32 @dx.op.textureLoad.f32(i32 66, %dx.types.Handle %3, i32 undef, i32 %125, i32 %126, i32 undef, i32 undef, i32 undef, i32 undef)  ; TextureLoad(srv,mipLevelOrSampleCount,coord0,coord1,coord2,offset0,offset1,offset2)
  %156 = extractvalue %dx.types.ResRet.f32 %155, 0
  %157 = extractvalue %dx.types.ResRet.f32 %155, 1
  %158 = extractvalue %dx.types.ResRet.f32 %155, 2
  %159 = extractvalue %dx.types.ResRet.f32 %155, 3
  br label %160

; <label>:160                                     ; preds = %154, %145
  %161 = phi float [ %137, %145 ], [ %156, %154 ]
  %162 = phi float [ %138, %145 ], [ %157, %154 ]
  %163 = phi float [ %139, %145 ], [ %158, %154 ]
  %164 = phi float [ %140, %145 ], [ %159, %154 ]
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %161)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %162)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %163)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %164)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!18}
!dx.entryPoints = !{!19}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 0}
!4 = !{!5, !8, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.Buffer<vector<float, 4> >"* undef, !"given", i32 0, i32 0, i32 1, i32 10, i32 0, !7}
!7 = !{i32 0, i32 9}
!8 = !{!9, !10, !11, !13, !15, !16, !17}
!9 = !{i32 0, %"class.RWTexture1D<float>"* undef, !"line", i32 0, i32 1, i32 1, i32 1, i1 false, i1 false, i1 false, !7}
!10 = !{i32 1, %"class.RWTexture2D<vector<float, 4> >"* undef, !"image", i32 0, i32 2, i32 1, i32 2, i1 false, i1 false, i1 false, !7}
!11 = !{i32 2, %"class.RWTexture2DArray<vector<unsigned int, 2> >"* undef, !"images", i32 0, i32 3, i32 1, i32 7, i1 false, i1 false, i1 false, !12}
!12 = !{i32 0, i32 5}
!13 = !{i32 3, %"class.RWTexture3D<vector<int, 4> >"* undef, !"solid", i32 0, i32 4, i32 1, i32 4, i1 false, i1 false, i1 false, !14}
!14 = !{i32 0, i32 4}
!15 = !{i32 4, %"class.RasterizerOrderedTexture2D<vector<float, 4> >"* undef, !"layers", i32 0, i32 5, i32 1, i32 2, i1 false, i1 false, i1 true, !7}
!16 = !{i32 5, %"class.RWBuffer<unsigned int>"* undef, !"counts", i32 0, i32 6, i32 1, i32 10, i1 false, i1 false, i1 false, !12}
!17 = !{i32 6, %"class.RasterizerOrderedBuffer<vector<int, 4> >"* undef, !"totals", i32 0, i32 7, i32 1, i32 10, i1 false, i1 false, i1 true, !14}
!18 = !{[6 x i32] [i32 4, i32 4, i32 15, i32 15, i32 15, i32 0]}
!19 = !{void ()* @shade, !"shade", !20, !4, !28}
!20 = !{!21, !25, null}
!21 = !{!22}
!22 = !{i32 0, !"SV_Position", i8 9, i8 3, !23, i8 4, i32 1, i8 4, i32 0, i8 0, !24}
!23 = !{i32 0}
!24 = !{i32 3, i32 7}
!25 = !{!26}
!26 = !{i32 0, !"SV_Target", i8 9, i8 16, !23, i8 0, i32 1, i8 4, i32 0, i8 0, !27}
!27 = !{i32 3, i32 15}
!28 = !{i32 0, i64 274432}
